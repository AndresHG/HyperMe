#!/bin/bash
# shellcheck disable=SC2154 # the caller sets the run's variables (tap, failures)
# Spec 671 AC-29, AC-30 (slice 8a): the live job's decisions, sourced by scripts/rig-live.sh after
# scripts/rig-e2e-lib.sh (whose say, ok, not_ok and tally it uses). Each decision reads files and
# numbers the run gathered and says yes or no; none starts, posts or reads anything live, so
# scripts/test-rig-live.sh proves each one offline.
#
#   live_names <list>                 the check names of rig/live-checks.txt, one a line
#   live_verdict <list>               AC-29: every listed check reported exactly once and ok
#   traced_verdict <count>            AC-29: at least MIN_DICTATIONS dictations traced
#   focus_verdict <log> <expect> <pid>
#                                     AC-30: the fixture held the front at every expected moment
#   paste_verdict <value file> <text> <dictations> <clipboard before> <clipboard after>
#                                     AC-30: each dictation is in the field, the clipboard is back
#   secure_verdict <seen> <secure length> <history before> <history after>
#                                     AC-30: a press into the secure field recorded nothing
#   moment <tag> <selection|->      asks the fixture for its state and expects it; a state not
#                                     written in 5 s is a fault even if it comes later
#   recorded_count                    every dictation row in any state plus every trace row of the
#                                     run's store, or empty when unreadable
#   live_close <list> [no soak]       the report's last line, `# exit N`, never 0 when the verdict
#                                     failed (an empty list included)
#   bubble_centre <windows> <pid>     the bubble's centre, `x y`, from scripts/rig-windows.swift's
#                                     list: the app's one small square window above normal ones
#
# Each prints its reasons on stdout, one a line, and returns 0 only when it holds. A reading that
# is missing or not a number is never a pass (R-8).

# The least number of scripted dictations a run must trace (AC-29).
MIN_DICTATIONS=20

is_count() { [[ "${1:-}" =~ ^[0-9]+$ ]]; }

live_names() {
  [ -r "$1" ] || return 1
  sed -e 's/#.*//' -e 's/[[:space:]]*$//' -e 's/^live:://' "$1" | grep -v '^[[:space:]]*$'
}

# AC-29: the report holds each listed check exactly once and every one is `ok`. A list that
# cannot be read or names nothing is red: a run that checked nothing has not passed. A check not
# reported exactly once gets a `not ok` line of its own here.
# R-10: <quarantined>, the names `scripts/ci-quarantine.sh live` prints (space or line separated):
# such a check's `not ok` or not measured is said, marked "(quarantined)", and is not red. A
# quarantined check that did not report exactly once is still red: it must run and be reported.
# Spec 1049, slice 1: <awaiting>, the live checks of rig/awaiting-checks.txt (awaiting_names, in
# scripts/rig-e2e-lib.sh), added red before the slice that makes them pass. Such a check's own
# `not ok`, once, is said, marked "(awaiting spec N slice M)", and is not red; its `ok`, a skip,
# or a `not ok` only a verdict wrote for it (not reported once), is red. So is a list that cannot
# be read, and a name on it that is not a check of <checks list>.
live_verdict() { # <checks list> [quarantined]
  local names quarantined awaiting
  quarantined=" $(echo "${2:-}" | tr '\n' ' ') "
  names=$(live_names "$1" 2> /dev/null)
  if [ -z "$names" ]; then
    echo "no check is listed in $1"
    return 1
  fi
  local t n red=0 line name
  if ! awaiting=$(awaiting_names live); then
    echo "$awaiting"
    red=1
    awaiting=""
  fi
  for t in $awaiting; do
    if ! printf '%s\n' "$names" | grep -qx "$t"; then
      echo "$t is on the awaiting list, but is not a check of $1"
      red=1
    elif grep -qx "ok $t" "$tap"; then
      echo "ok $t passes now: take it off rig/awaiting-checks.txt in this pull request"
      red=1
    elif ! awaited "$tap" "$t"; then
      echo "$t awaits a slice, but did not report not ok exactly once"
      red=1
    fi
  done
  awaiting=" $(echo "$awaiting" | tr '\n' ' ') "
  for t in $names; do
    # A check not measured (`ok <name> # SKIP …`, AC-8b-1) is reported, never green.
    n=$(grep -cE "^(not )?ok $t( # SKIP .*)?\$" "$tap")
    if [ "$n" -ne 1 ]; then
      not_ok "$t" "reported $n times, not once"
      red=1
    fi
  done
  while IFS= read -r line; do
    name=${line#not ok }
    name=${name#ok }
    name=${name%% *}
    if [ "$line" = "not ok $name" ] && [[ "$awaiting" == *" $name "* ]]; then
      # Red above when it was a verdict's line, not the check's own.
      echo "$line (awaiting spec $(awaiting_slice live "$name" | sed 's|/| slice |'))"
      continue
    fi
    case "$quarantined" in
      *" $name "*) echo "$line (quarantined)" ;;
      *)
        echo "$line"
        red=1
        ;;
    esac
  done < <(grep -E '^not ok |^ok [^ ]+ # SKIP ' "$tap")
  return "$red"
}

# AC-8b-1: the soak. <traced> dictations of the soak traced, the app's physical footprint in KiB
# after the 5th and after the 30th (scripts/sample-lib.sh, hm_footprint_kib), and the number of
# crash files of the run. Says why on stdout. Status 0 green; 1 red (a crash file, whatever else
# was read, or growth over SOAK_GROWTH_KIB); 3 not measured (fewer than SOAK_DICTATIONS traced,
# or a reading or count it could not take), which is never green.
SOAK_DICTATIONS=30
SOAK_GROWTH_KIB=5120
# 30 dictations over 30 minutes: one a minute.
# shellcheck disable=SC2034 # read by scripts/rig-live.sh
SOAK_GAP_MS=60000
soak_verdict() {
  local traced=$1 first=$2 last=$3 crashes=$4
  if is_count "$crashes" && [ "$crashes" -gt 0 ]; then
    echo "$crashes crash files during the run"
    return 1
  fi
  if ! is_count "$crashes"; then
    echo "not measured: the crash files could not be counted ('$crashes')"
    return 3
  fi
  if ! is_count "$traced" || [ "$traced" -lt "$SOAK_DICTATIONS" ]; then
    echo "not measured: ${traced:-no} dictations traced, under $SOAK_DICTATIONS"
    return 3
  fi
  if ! is_count "$first" || ! is_count "$last"; then
    echo "not measured: a memory reading could not be taken (5th: '$first' KiB, 30th: '$last' KiB)"
    return 3
  fi
  if [ $((last - first)) -gt "$SOAK_GROWTH_KIB" ]; then
    echo "memory grew $((last - first)) KiB between the 5th and the 30th dictation, over $SOAK_GROWTH_KIB"
    return 1
  fi
  echo "memory grew $((last - first)) KiB between the 5th and the 30th dictation"
}

# #1028: what coming back did to Home, one word a case or the reason it failed: <open> `kept`
# (a real click on the app's Dock tile with a correction open left the page and its text),
# <switched> and <clicked> `kept` (the same after a real ⌘Tab, and after a real click on Home),
# <minimised> `restored` (a minimised Home came back, the correction still there), <closed> `home`
# (with Home closed, the app opened again showed Home at its home page).
dock_verdict() { # <open> <minimised> <closed> <switched> <clicked>
  local open=$1 minimised=$2 closed=$3 switched=$4 clicked=$5 bad=0
  if [ "$open" != kept ]; then echo "with a correction open: ${open:-not run}"; bad=1; fi
  if [ "$switched" != kept ]; then echo "back with ⌘Tab: ${switched:-not run}"; bad=1; fi
  if [ "$clicked" != kept ]; then echo "back with a click on Home: ${clicked:-not run}"; bad=1; fi
  if [ "$minimised" != restored ]; then echo "with Home minimised: ${minimised:-not run}"; bad=1; fi
  if [ "$closed" != home ]; then echo "with Home closed: ${closed:-not run}"; bad=1; fi
  return "$bad"
}

# Spec 1049 AC-6 (R-19, R-7): the panel follows a drag of Hyper. <samples> is the frame sampler's
# file (`rig-windows frames`, scripts/rig-windows.swift): `# usable X Y W H`, then one line a
# display frame, `<ms> <Hyper x y w h> <panel x y w h>` (`-` for a window not on screen), both
# from the window server in the same call, top-left points. In every frame the panel is on screen
# and fully inside the usable area, and the offset from Hyper's origin to the panel's corner
# nearest Hyper's middle stays within DRAG_HOLD_PT of the settled one. A change past that opens a
# hop: for DRAG_HOP_MS any offset is allowed, then the panel must be on Hyper's other side on
# some axis (else it moved without a hop), its new offset settles, and another hop may not start
# within DRAG_HOP_BACK_MS (R-7; the exception for a side with no room at all, #1235, needs a far
# faster drag than this one). AC-6's drag goes through a hop, so a drag with none is red.
# AC-6's one `placed` per hop with the new side, and Hyper's set_sheet_open side following it, are
# drag_log_verdict's, below; the live job judges both (drag_full_verdict). Not here: R-19's other
# exception (while the panel shrinks, the offset is the one geometry gives for that frame; a shrink
# that moves the nearest corner reads as a jump). The live drag never shrinks the panel (it has
# room on the side it hops to); the shrink is geometry's unit tests' (AC-5).
# Status 0 green; 1 red; 3 not measured (no usable area, no sample, Hyper on screen in no frame,
# or moved in fewer than DRAG_MIN_MOVED frames: the drag did not happen), never green. Says the
# frames, hops and largest offset change, and the sampler's own cost line when there is one.
# #1107 (spec 1049 slice 3): a real click on a tab of the native panel. <folder> holds the
# accessibility reader's trees of the panel (rig/probe/Reader.swift, through panel_read) after a
# real click on Hyper (opened.jsonl), then after a real click at the centre of the Chat tab's frame
# (chat.jsonl), then at To do's (todo.jsonl). Each click must switch the tab shown, through Swift's
# own event path. Not measured (3) without the first tree (no reader, or no Hyper to click); red
# when the panel had no Chat tab with a frame, or a click left the tab shown where it was.
tab_click_verdict() { # <folder>
  local chat todo
  [ -r "$1/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$1' (no reader, or no Hyper to click)"; return 3; }
  if ! panel_point "$1/opened.jsonl" tab:chat > /dev/null; then
    echo "no Chat tab with a frame in the panel after a click on Hyper: $(head -c 200 "$1/opened.jsonl")"
    return 1
  fi
  chat=$(panel_shown_tab "$1/chat.jsonl")
  todo=$(panel_shown_tab "$1/todo.jsonl")
  if [ "$chat" != tab:chat ] || [ "$todo" != tab:todo ]; then
    echo "after a click on Chat the tab shown was '${chat}', after one on To do '${todo}'"
    return 1
  fi
  echo "Chat, then To do, each shown after a click on it"
}

# Spec 1049 slice 3 (AC-8, R-10): a hovered mail row. <folder> holds the reader's trees of the
# panel after a real click on Hyper (opened.jsonl), after the real pointer rested 700 ms on the mail
# row (over.jsonl), and after it left for 700 ms (away.jsonl). Resting on the row grows it with
# Reply, Draft and ⋯ (reply:, draft:, more: and the row's id); leaving collapses it, and they are
# gone. Not measured (3) without the first tree (no reader, no seed, or no Hyper to click); red
# when that tree has no mail row with a frame, or either later tree is missing or wrong.
hover_verdict() { # <folder>
  local mail a over="" away=""
  [ -r "$1/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$1' (no reader, no seed, or no Hyper to click)"; return 3; }
  if ! mail=$(panel_row "$1/opened.jsonl" mail) || ! panel_point "$1/opened.jsonl" "row:$mail" > /dev/null; then
    echo "no mail row with a frame in the panel after a click on Hyper: $(head -c 200 "$1/opened.jsonl")"
    return 1
  fi
  [ -r "$1/over.jsonl" ] || { echo "no tree read with the pointer on $mail"; return 1; }
  [ -r "$1/away.jsonl" ] || { echo "no tree read with the pointer away from $mail"; return 1; }
  for a in reply draft more; do
    panel_has "$1/over.jsonl" "$a:$mail" || over="$over $a"
    if panel_has "$1/away.jsonl" "$a:$mail"; then away="$away $a"; fi
  done
  if [ -n "$over" ] || [ -n "$away" ]; then
    echo "with the pointer on $mail missing:${over:- none}; with it away still shown:${away:- none}"
    return 1
  fi
  echo "$mail grew with Reply, Draft and ⋯ under the pointer, and collapsed when it left"
}

# Spec 1049 slice 3 (AC-8, 5.4, 5.6; the slice's reviews): the panel's keys as a hand types them,
# with the fixture in front. <folder> holds the reader's trees and menus that scripts/rig-live.sh
# keeps (run 2d) and the keys the fixture received:
#   opened.jsonl      after a real click on Hyper: a mail row with nothing selected, and no
#                     "Click to choose" (`click-to-choose`), the keys being held;
#   selected.jsonl    after real ↓ to it: it is selected (grown with its ⋯), still no "Click to
#                     choose", and drawn selected alone (AC-10a, Q-8: a reader reads it selected;
#                     none on open, none once the keys let go);
#   menu.jsonl        after ⇧↵: the ⋯ menu with its four items;
#   chose.jsonl       after ↓ ↓ ↓ ↓ ↵ in the menu: Not now hid the row;
#   undone.jsonl      after ⌘Z: the row is back;
#   letgo.jsonl       after a real letter typed into the fixture: "Click to choose" shows (the
#                     keys let go, 5.4);
#   menu2.jsonl       on a second opening, after ↓ to the row and ⇧↵: the menu again;
#   menu-after-escape.jsonl, after-escape.jsonl   after Esc: no menu, the panel still shown;
#   keys.txt          the fixture's keydown lines over all of that, raw: exactly one
#                     `keydown code=0` (the letter that let the keys go reached the app in front,
#                     5.4), and no other key (each other line is a panel key the app let through);
#   third.jsonl, passed.txt, menu-passed.jsonl    on a third opening with nothing selected, a
#                     real ⇧↵: the fixture got exactly that one Return, and no menu opened.
# Not measured (3) without the first tree (no reader, no seed, or no Hyper to click); red for each
# step that did not happen, said in order.
# drawn_selected <tree>: the ids of the rows a reader reads selected (the row drawn selected), on one
# line, space-separated; empty when none.
drawn_selected() {
  jq -r 'select((.id // "") | startswith("row:")) | select(.selected == true) | .id' "$1" 2> /dev/null | tr '\n' ' ' | sed 's/ $//'
}
menu_keys_verdict() { # <folder>
  local d=$1 mail got
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, no seed, or no Hyper to click)"; return 3; }
  if ! mail=$(panel_row "$d/opened.jsonl" mail); then
    echo "no mail row in the panel after a click on Hyper: $(head -c 200 "$d/opened.jsonl")"
    return 1
  fi
  if panel_has "$d/opened.jsonl" "more:$mail"; then echo "$mail was selected before any ↓"; return 1; fi
  panel_has "$d/selected.jsonl" "more:$mail" || { echo "real ↓ did not select $mail"; return 1; }
  # AC-10a, Q-8: under held keys the row ↓ chose is drawn selected, alone, as a reader sees it (the
  # e2e's keys are not held, so only this run sees the highlight); none on open.
  got=$(drawn_selected "$d/opened.jsonl")
  [ -z "$got" ] || { echo "the tree shows $got drawn selected before any ↓"; return 1; }
  got=$(drawn_selected "$d/selected.jsonl")
  [ "$got" = "row:$mail" ] || { echo "after a real ↓ the tree shows '${got}' drawn selected, not row:$mail"; return 1; }
  # 5.4: the keys are held on open and after a panel key, so "Click to choose" does not show.
  for got in opened selected; do
    if panel_has "$d/$got.jsonl" click-to-choose; then echo "the panel said Click to choose in $got.jsonl, with its keys held"; return 1; fi
  done
  got=$(panel_menu_verdict "$d/menu.jsonl") || { echo "after a real ⇧↵ on $mail: ${got:-no menu read}"; return 1; }
  [ -r "$d/chose.jsonl" ] || { echo "no tree read after ↓ ↓ ↓ ↓ ↵ in the menu"; return 1; }
  if panel_has "$d/chose.jsonl" "row:$mail"; then echo "↓ ↓ ↓ ↓ ↵ in the menu did not hide $mail (Not now)"; return 1; fi
  panel_has "$d/undone.jsonl" "row:$mail" || { echo "a real ⌘Z after Not now did not bring $mail back"; return 1; }
  panel_has "$d/letgo.jsonl" click-to-choose || { echo "after a real letter typed into the app in front, the panel did not say Click to choose (the keys let go)"; return 1; }
  got=$(drawn_selected "$d/letgo.jsonl")
  [ -z "$got" ] || { echo "the tree still shows $got drawn selected once the keys let go"; return 1; }
  got=$(panel_menu_verdict "$d/menu2.jsonl") || { echo "on the second opening, after ⇧↵ on $mail: ${got:-no menu read}"; return 1; }
  if [ -n "$(jq -c 'select(.role == "AXMenu")' "$d/menu-after-escape.jsonl" 2> /dev/null)" ]; then
    echo "the ⋯ menu still open after a real Esc"
    return 1
  fi
  panel_has "$d/after-escape.jsonl" "row:$mail" || { echo "a real Esc on the menu did not leave the panel shown"; return 1; }
  [ -r "$d/keys.txt" ] || { echo "no log of the fixture's keys (keys.txt)"; return 1; }
  got=$(grep -c '^keydown code=0$' "$d/keys.txt")
  if [ "$got" = 0 ]; then echo "the letter typed into the fixture never reached it"; return 1; fi
  if [ "$got" != 1 ]; then echo "the fixture got the letter $got times, not once"; return 1; fi
  got=$(grep -v '^keydown code=0$' "$d/keys.txt" | tr '\n' ' ')
  if [ -n "$got" ]; then echo "the fixture's field received the panel's keys: $got"; return 1; fi
  [ -r "$d/third.jsonl" ] || { echo "no tree of the panel on the third opening"; return 1; }
  if panel_has "$d/third.jsonl" "more:$mail"; then echo "$mail was selected on the third opening"; return 1; fi
  got=$(tr '\n' ' ' < "$d/passed.txt" 2> /dev/null)
  if [ "$got" != "keydown code=36 " ]; then
    echo "a real ⇧↵ with nothing selected reached the fixture as '${got}', not one Return"
    return 1
  fi
  if [ -n "$(jq -c 'select(.role == "AXMenu")' "$d/menu-passed.jsonl" 2> /dev/null)" ]; then
    echo "a real ⇧↵ with nothing selected opened the ⋯ menu"
    return 1
  fi
  echo "↓ selected $mail, ⇧↵ opened ⋯, ↓ ↓ ↓ ↓ ↵ chose Not now, ⌘Z undid it, a letter let the keys go, Esc closed only the menu, none reached the fixture; with nothing selected ⇧↵ reached it"
}

# Spec 1049 AC-7 (slice 4): ⌘↵ pastes a dictation again into the app in front. <folder> holds:
#   newest.tsv        the newest done dictation in the store, `<id><tab><text>`
#   opened.jsonl      the reader's tree after a real click on Hyper
#   dictations.jsonl  after a real click at the centre of the Dictations tab's frame
#   value.txt         the fixture's field after a real ↓ and a real ⌘↵, the field emptied before
#   keys.txt          every key the fixture received from the ↓ on
#   after.jsonl       the tree after ⌘↵
#   gone.txt          `yes` when the panel had closed within 5 s of a real Esc after ⌘↵
#   esc-keys.txt      every key the fixture received from that Esc on
# Dictations must show with that dictation as its first row; the field then holds exactly its
# text, and neither ↓ nor ↵ reached the fixture (the panel held them). The panel's keys are still
# held after ⌘↵ (5.4: HyperMe's own ⌘V is no key typed into the app in front), so the panel
# still shows Dictations without "Click to choose", and a real Esc closes it without reaching
# the fixture. Not measured (3) without the first tree (no reader, or no Hyper to click); red
# for the first step that did not happen.
paste_again_verdict() { # <folder>
  local d=$1 id text first got
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  IFS=$'\t' read -r id text < "$d/newest.tsv" 2> /dev/null
  [ -n "${id:-}" ] && [ -n "${text:-}" ] || { echo "no done dictation in the store to paste again"; return 1; }
  panel_point "$d/opened.jsonl" tab:dictations > /dev/null || { echo "no Dictations tab with a frame after a click on Hyper"; return 1; }
  got=$(panel_shown_tab "$d/dictations.jsonl")
  [ "$got" = tab:dictations ] || { echo "after a real click on Dictations the tab shown was '${got}'"; return 1; }
  first=$(panel_rows "$d/dictations.jsonl" | head -1)
  [ "$first" = "dictation:$id" ] || { echo "Dictations' first row is '${first}', not the newest dictation:$id"; return 1; }
  [ -r "$d/value.txt" ] || { echo "the fixture's field could not be read after ⌘↵"; return 1; }
  got=$(cat "$d/value.txt")
  [ "$got" = "$text" ] || { echo "after a real ↓ and ⌘↵ the fixture's field holds '${got}', not '$text'"; return 1; }
  [ -r "$d/keys.txt" ] || { echo "no log of the fixture's keys (keys.txt)"; return 1; }
  if grep -qE '^keydown code=(36|125)$' "$d/keys.txt"; then
    echo "the panel's keys reached the fixture: $(grep -E '^keydown code=(36|125)$' "$d/keys.txt" | tr '\n' ' ')"
    return 1
  fi
  [ -r "$d/after.jsonl" ] || { echo "no tree of the panel read after ⌘↵"; return 1; }
  got=$(panel_shown_tab "$d/after.jsonl")
  [ "$got" = tab:dictations ] || { echo "after ⌘↵ the panel showed '${got}', not Dictations"; return 1; }
  if panel_has "$d/after.jsonl" click-to-choose; then
    echo "after ⌘↵ the panel said Click to choose: HyperMe's own paste let go of its keys"
    return 1
  fi
  [ "$(cat "$d/gone.txt" 2> /dev/null)" = yes ] || { echo "the panel still open 5 s after a real Esc that followed ⌘↵"; return 1; }
  if grep -q '^keydown code=53$' "$d/esc-keys.txt" 2> /dev/null; then
    echo "the Esc after ⌘↵ reached the fixture: the panel no longer held its keys"
    return 1
  fi
  echo "a real ↓ and ⌘↵ on Dictations pasted dictation:$id into the fixture, neither key reached it, the keys stayed held, and a real Esc closed the panel"
}

# Spec 1049 AC-7 (slice 4): a real double-click on a dictation copies it and opens History at it.
# <folder> holds newest.tsv (as above), opened.jsonl (the reader's tree with Dictations shown),
# clip.txt (the clipboard after the double-click), hash.txt (Home's location.hash) and gone.txt
# (`yes` when the panel had closed). Not measured (3) without the tree; red when the newest
# dictation had no row with a frame, the clipboard does not hold its text, Home is not at
# #history/<id>, or the panel stayed.
double_click_verdict() { # <folder>
  local d=$1 id text got
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  IFS=$'\t' read -r id text < "$d/newest.tsv" 2> /dev/null
  [ -n "${id:-}" ] && [ -n "${text:-}" ] || { echo "no done dictation in the store to double-click"; return 1; }
  panel_point "$d/opened.jsonl" "row:dictation:$id" > /dev/null || { echo "no row:dictation:$id with a frame on Dictations"; return 1; }
  got=$(cat "$d/clip.txt" 2> /dev/null)
  [ "$got" = "$text" ] || { echo "after a real double-click the clipboard holds '${got}', not '$text'"; return 1; }
  got=$(cat "$d/hash.txt" 2> /dev/null)
  [ "$got" = "#history/$id" ] || { echo "after a real double-click Home's address is '${got}', not #history/$id"; return 1; }
  [ "$(cat "$d/gone.txt" 2> /dev/null)" = yes ] || { echo "the panel stayed open after History opened"; return 1; }
  echo "a real double-click on dictation:$id copied it and opened History at it, and the panel closed"
}

DRAG_HOLD_PT=1
DRAG_HOP_MS=250
DRAG_HOP_BACK_MS=400
DRAG_MIN_MOVED=30
drag_verdict() { # <samples>
  [ -r "$1" ] || { echo "not measured: no samples at '$1'"; return 3; }
  grep '^# cost ' "$1" | sed 's/^# //'
  awk -F'\t' -v hold="$DRAG_HOLD_PT" -v hopms="$DRAG_HOP_MS" -v backms="$DRAG_HOP_BACK_MS" -v minmoved="$DRAG_MIN_MOVED" '
    function abs(v) { return v < 0 ? -v : v }
    function sgn(v) { return v > 0.5 ? 1 : (v < -0.5 ? -1 : 0) }
    /^# usable / { split($0, u, " "); ux = u[3]; uy = u[4]; uw = u[5]; uh = u[6]; usable = 1; next }
    /^#/ { next }
    NF < 9 { next }
    {
      n++
      t = $1; hx = $2; hy = $3; hw = $4; hh = $5; px = $6; py = $7; pw = $8; ph = $9
      if (hx == "-") { nohyper++; next }
      seenhyper++
      if (havelast && (abs(hx - lx) > 0.5 || abs(hy - ly) > 0.5)) moved++
      lx = hx; ly = hy; havelast = 1
      if (px == "-") { if (!nopanel++) firstgone = t; next }
      seenpanel++
      if (px < ux - 0.5 || py < uy - 0.5 || px + pw > ux + uw + 0.5 || py + ph > uy + uh + 0.5) {
        if (!outside++) firstout = t
      }
      cx = hx + hw / 2; cy = hy + hh / 2
      best = -1
      for (i = 0; i < 4; i++) {
        kx = px + (i % 2) * pw; ky = py + int(i / 2) * ph
        d = (kx - cx) ^ 2 + (ky - cy) ^ 2
        if (best < 0 || d < best) { best = d; ox = kx - hx; oy = ky - hy }
      }
      sx = sgn(px + pw / 2 - cx); sy = sgn(py + ph / 2 - cy)
      if (!settled) { sox = ox; soy = oy; ssx = sx; ssy = sy; settled = 1; next }
      if (inhop) {
        if (t - hopstart < hopms) next
        inhop = 0
        if (sx == hsx && sy == hsy) {
          if (!jumps++) firstjump = hopstart
        } else {
          hops++
          if (lasthop != "" && hopstart - lasthop < backms) { if (!back++) firstback = hopstart }
          lasthop = hopstart
        }
        sox = ox; soy = oy; ssx = sx; ssy = sy
        next
      }
      dev = abs(ox - sox) > abs(oy - soy) ? abs(ox - sox) : abs(oy - soy)
      if (dev > hold) { inhop = 1; hopstart = t; hsx = ssx; hsy = ssy; if (dev > worst) worst = dev; next }
      if (dev > held) held = dev
    }
    END {
      if (!usable) { print "not measured: the samples name no usable area"; exit 3 }
      if (n == 0) { print "not measured: no sample was taken"; exit 3 }
      if (seenhyper == 0) { print "not measured: Hyper was on screen in none of " n " frames"; exit 3 }
      if (seenpanel == 0) { print "the panel was on screen in none of " n " frames"; exit 1 }
      if (moved < minmoved) { print "not measured: Hyper moved in " moved + 0 " of " n " frames, under " minmoved ": the drag did not happen"; exit 3 }
      bad = 0
      if (nopanel) { print "the panel was off screen in " nopanel " of " n " frames, first at " firstgone " ms"; bad = 1 }
      if (outside) { print "the panel was outside the usable area in " outside " frames, first at " firstout " ms"; bad = 1 }
      if (jumps) { print "the offset moved past " hold " pt without a hop " jumps " times, first at " firstjump " ms"; bad = 1 }
      if (back) { print "a hop came within " backms " ms of the one before, first at " firstback " ms"; bad = 1 }
      if (inhop) { print "a change of the offset at " hopstart " ms had not settled when the samples ended"; bad = 1 }
      if (!hops) { print "no hop: AC-6 drags Hyper through one, so the panel has to change sides"; bad = 1 }
      printf "%d frames, Hyper moved in %d, %d hops; outside hops the offset held within %.1f pt\n", n, moved, hops, held
      exit bad
    }' "$1"
}

# --- Spec 1049 slice 6: the panel's notes, the grip, Reset position and the idle close -----------
# Rust's notes on the panel (rig.rs, `GET /rig/panel-log`): a JSON array, oldest first, each with
# `at` (Unix ms, the wall clock) and `what`: `placed` (Swift's event as Rust received it: `side`,
# and `dragging` while Hyper is dragged), `hyper_side` (what Rust told Hyper, set_sheet_open:
# `open`, `side`), `place` (a place Rust sent: x y w h top-left, `hop`), `drag_ended` (Hyper let
# go) and `closed` (the panel closed). rig-live.sh keeps the notes from a mark before each step.

# AC-6 (R-54, Q-3): during the drag, Rust received one `placed` per hop (<hops>, from the frames),
# each on the side other than the one before, and Hyper turned to it (a `hyper_side` with that side
# before the next `placed`); the drop is in the notes, and no `placed` after it changed the side.
# Swift's report at the drop is one more `placed` on the same side, handled before the drop's note
# or after it; a second one during the drag is a fault.
# Says each fault; 0 when none. An unreadable log is red, never green.
drag_log_verdict() { # <notes> <hops>
  local why
  why=$(jq -r --argjson hops "$2" '
    if type != "array" then "the panel log (GET /rig/panel-log) was not read" else
    reduce .[] as $e ({side: null, wait: null, n: 0, same: 0, dropped: false, faults: []};
      if $e.what == "placed" then
        (if .dropped then
           (if .side != null and $e.side != .side then .faults += ["the side changed to \($e.side) after the drop (Q-3)"] else . end)
         elif $e.dragging == true and $e.side == .side then
           .same += 1
           | (if .same == 2 then .faults += ["more than one placed (the drop, once) kept the side \($e.side) during the drag: no hop"] else . end)
         elif $e.dragging == true then
           .n += 1
           | (if .wait != null then .faults += ["Hyper did not turn to \(.wait) after the hop (set_sheet_open)"] else . end)
           | .wait = $e.side
         else . end)
        | .side = $e.side
      elif $e.what == "hyper_side" and $e.open == true and .wait != null and $e.side == .wait then .wait = null
      elif $e.what == "drag_ended" then .dropped = true
      else . end)
    | (if .wait != null then .faults += ["Hyper did not turn to \(.wait) after the hop (set_sheet_open)"] else . end)
    | (if .dropped then . else .faults += ["no drop of Hyper in the panel log"] end)
    | (if .n != $hops then .faults += ["Rust received \(.n) placed during the drag for \($hops) hops (AC-6: one per hop, with the new side)"] else . end)
    | .faults | join("\n") end' "$1" 2> /dev/null) || why="the panel log (GET /rig/panel-log) was not read"
  [ -z "$why" ] && return 0
  echo "$why"
  return 1
}

# AC-6 in full: drag_verdict on the frames, then drag_log_verdict on the notes with the hops the
# frames counted. Not measured (3) whenever the frames are; otherwise red when either is.
drag_full_verdict() { # <samples> <notes>
  local out status=0 hops
  out=$(drag_verdict "$1") || status=$?
  [ -n "$out" ] && echo "$out"
  [ "$status" = 3 ] && return 3
  hops=$(printf '%s\n' "$out" | sed -n 's/.* \([0-9][0-9]*\) hops; .*/\1/p' | tail -1)
  drag_log_verdict "$2" "${hops:-0}" || status=1
  return "$status"
}

# grip_point <tree> <Hyper's centre "x y">: where a hand takes the grip (5.3): the centre of the
# element `grip` when the panel names one, else 6 pt inside the window's corner farthest from Hyper
# (on the left when the panel is centred over Hyper, as Swift's `gripCorner` draws it).
grip_point() {
  local f
  panel_point "$1" grip 2> /dev/null && return 0
  f=$(panel_window_frame "$1") || return 1
  awk -v f="$f" -v h="$2" 'function abs(v) { return v < 0 ? -v : v }
    BEGIN {
      split(f, a, " "); split(h, p, " ")
      x = (abs(p[1] - a[1]) >= abs(p[1] - a[1] - a[3])) ? a[1] + 6 : a[1] + a[3] - 6
      y = (abs(p[2] - a[2]) > abs(p[2] - a[2] - a[4])) ? a[2] + 6 : a[2] + a[4] - 6
      printf "%d %d\n", int(x + 0.5), int(y + 0.5)
    }'
}
# toward <point "x y"> <Hyper's centre "x y"> <pt>: the point moved that far toward Hyper on each axis.
toward() {
  awk -v a="$1" -v h="$2" -v d="$3" 'BEGIN {
    split(a, p, " "); split(h, q, " ")
    printf "%d %d\n", p[1] + (q[1] > p[1] ? d : -d), p[2] + (q[2] > p[2] ? d : -d)
  }'
}

# 5.3 (R-38 to R-40): the grip. <folder> holds the reader's trees of the panel: opened.jsonl (a
# real click on Hyper), resized.jsonl (after a real drag of the grip GRIP_DRAG_PT toward Hyper on
# each axis), reopened.jsonl (closed and opened again by real clicks on Hyper), reset.jsonl (after
# a real double-click on the grip), and hyper.txt, Hyper's centre. Green when the drag left the
# panel that much smaller on each axis (within 2 pt: the grip stays under the pointer) with its
# corner beside Hyper where it was (within 1 pt), the reopened panel kept that size, and the
# double-click gave 420 by 520. The same drag of the grip again, after a real drag of Hyper to the
# right that slid the panel (slid.jsonl, slid-resized.jsonl, slid-hyper.txt), did the same: the
# panel leans left there, so once across and its right edge stays (reviews of PR 1232). A panel
# centred over Hyper (its middle within GRIP_CENTRED_PT of Hyper's: the bottom centre, where a
# fresh data folder puts Hyper) shrinks evenly both ways, so twice that across, and keeps its
# middle and its edge beside Hyper instead of a corner (interface.md, "Resize, hop and drop").
# Either way no smaller than 360 by 400 (R-39). The grip leaves the keyboard where it was (R-42): after its
# drag and after its double-click the fixture is in front and key, and a real letter typed then
# landed in its field (before.state, dragged.state, doubled.state: one letter longer each time).
# Not measured (3) without opened.jsonl. Says each fault.
GRIP_DRAG_PT=40
GRIP_CENTRED_PT=2
# grip_moved <frame before> <frame after> <Hyper's centre>: the drag of the grip did what grip_verdict
# asks of it; else what it did instead.
grip_moved() {
  awk -v o="$1" -v r="$2" -v h="$3" -v d="$GRIP_DRAG_PT" -v c="$GRIP_CENTRED_PT" 'function abs(v) { return v < 0 ? -v : v }
      BEGIN {
        split(o, a, " "); split(r, b, " "); split(h, p, " "); bad = 0
        centred = abs(p[1] - (a[1] + a[3] / 2)) <= c
        w = a[3] - (centred ? 2 : 1) * d; if (w < 360) w = 360
        hh = a[4] - d; if (hh < 400) hh = 400
        if (abs(b[3] - w) > 2 || abs(b[4] - hh) > 2) {
          printf "the drag on the grip left the panel at %d by %d, not %d by %d\n", b[3], b[4], w, hh; bad = 1
        }
        nx = centred ? 0.5 : ((abs(p[1] - a[1]) < abs(p[1] - a[1] - a[3])) ? 0 : 1)
        ny = (abs(p[2] - a[2]) < abs(p[2] - a[2] - a[4])) ? 0 : 1
        ax = a[1] + nx * a[3]; ay = a[2] + ny * a[4]; bx = b[1] + nx * b[3]; by = b[2] + ny * b[4]
        if (abs(ax - bx) > 1 || abs(ay - by) > 1) {
          printf "the %s beside Hyper moved from %d %d to %d %d (R-38)\n", centred ? "middle of the edge" : "corner", ax, ay, bx, by; bad = 1
        }
        exit bad
      }'
}
grip_verdict() { # <folder>
  local d=$1 o r f bad=0
  [ -r "$d/opened.jsonl" ] || { echo "not measured: the panel never opened (no reader, or no Hyper to click)"; return 3; }
  o=$(panel_window_frame "$d/opened.jsonl") || { echo "the opened panel's tree has no window frame"; return 1; }
  [ -r "$d/hyper.txt" ] || { echo "Hyper's place was not kept (hyper.txt)"; return 1; }
  if ! r=$(panel_window_frame "$d/resized.jsonl"); then
    echo "no panel read after the grip's drag"
    bad=1
  else
    grip_moved "$o" "$r" "$(cat "$d/hyper.txt")" || bad=1
    if ! f=$(panel_window_frame "$d/reopened.jsonl"); then
      echo "no panel read after it was closed and opened again"
      bad=1
    elif ! awk -v r="$r" -v f="$f" 'BEGIN { split(r, b, " "); split(f, c, " "); d1 = b[3] - c[3]; d2 = b[4] - c[4]; exit !(d1 * d1 <= 1 && d2 * d2 <= 1) }'; then
      echo "opened again at ${f#* * } (w h), not at the size the grip left, ${r#* * } (R-40)"
      bad=1
    fi
  fi
  if ! f=$(panel_window_frame "$d/reset.jsonl"); then
    echo "no panel read after a double-click on the grip"
    bad=1
  elif ! awk -v f="$f" 'BEGIN { split(f, c, " "); d1 = c[3] - 420; d2 = c[4] - 520; exit !(d1 * d1 <= 1 && d2 * d2 <= 1) }'; then
    echo "a double-click on the grip left the panel at ${f#* * } (w h), not 420 520"
    bad=1
  fi
  if ! o=$(panel_window_frame "$d/slid.jsonl") || ! r=$(panel_window_frame "$d/slid-resized.jsonl"); then
    echo "no panel read after Hyper was dragged to the right, or after the grip's drag there"
    bad=1
  elif ! awk -v o="$o" -v h="$(cat "$d/slid-hyper.txt" 2> /dev/null)" -v c="$GRIP_CENTRED_PT" 'BEGIN { split(o, a, " "); split(h, p, " "); m = a[1] + a[3] / 2 - p[1]; exit !(p[1] != "" && (m > c || m < -c)) }'; then
    echo "after Hyper was dragged to the right the panel is still centred over it: it never slid, so the grip there was not tested"
    bad=1
  elif ! f=$(grip_moved "$o" "$r" "$(cat "$d/slid-hyper.txt" 2> /dev/null)"); then
    echo "after Hyper was dragged to the right: $f"
    bad=1
  fi
  local s text n
  if ! in_front "$d/before.state"; then echo "the fixture was not key before the panel opened, so the grip was not what took the keyboard: $(cat "$d/before.state" 2> /dev/null)"; bad=1; fi
  n=$(state_of "$d/before.state" text)
  for s in dragged doubled; do
    if ! in_front "$d/$s.state"; then echo "the grip took the keyboard ($s): the fixture is not key: $(cat "$d/$s.state" 2> /dev/null)"; bad=1; fi
    text=$(state_of "$d/$s.state" text)
    if ! [ "${n:-x}" -ge 0 ] 2> /dev/null || [ "${text:-}" != $((n + 1)) ]; then
      echo "the letter typed after the grip was $s did not land in the fixture's field (its text ${n:-unread}, then ${text:-unread}) (R-42)"
      bad=1
    fi
    n=$text
  done
  return "$bad"
}

# #1239 AC-6 (5.2, D-10): a panel made very tall, then one made very wide, by real drags of the grip,
# is carried by a real drag of Hyper to where its side is too small to use, and dropped. <folder>
# holds, for `tall` and `wide`: <name>-opened.jsonl (after the click on Hyper), <name>-made.jsonl (after the grip's drag), <name>-dropped.jsonl
# (after the drop), <name>-hyper.txt (Hyper's centre at rest there) and <name>-frames.tsv, whose
# `# usable` line is the screen's. Green when each lies on Hyper's other side (below; to the right),
# at least 360 by 400, inside the 12 pt margin (within 1 pt). Not measured (3) when the panel did not
# open for one, or when the case is not the one meant: its old side still usable, or the other side with
# room for the whole size made, where it hopped before #1239 too. Says each fault.
hop_verdict() { # <folder>
  local d=$1 name made dropped got bad=0 unmeasured=0
  for name in tall wide; do
    [ -r "$d/$name-opened.jsonl" ] || { echo "$name: not measured: the panel never opened for it"; unmeasured=1; continue; }
    if ! made=$(panel_window_frame "$d/$name-made.jsonl"); then echo "$name: no panel read after the grip's drag"; bad=1; continue; fi
    if ! dropped=$(panel_window_frame "$d/$name-dropped.jsonl"); then echo "$name: no panel read after the drop"; bad=1; continue; fi
    got=0
    awk -v n="$name" -v m="$made" -v f="$dropped" -v h="$(cat "$d/$name-hyper.txt" 2> /dev/null)" \
      -v u="$(sed -n 's/^# usable //p' "$d/$name-frames.tsv" 2> /dev/null | head -1)" 'BEGIN {
        if (split(h, p, " ") != 2 || split(u, s, " ") != 4) { print n ": not measured: Hyper or the usable area was not found after the drop"; exit 3 }
        split(m, a, " "); split(f, b, " ")
        # Along the axis the panel is long on: 48 pt is half of Hyper, 8 the gap, 12 the margin.
        k = (n == "tall") ? 2 : 1; least = (n == "tall") ? 400 : 360
        old = p[k] - 56 - s[k] - 12
        new = s[k] + s[k + 2] - 12 - p[k] - 56
        if (old >= least) { printf "%s: not measured: Hyper rests at %s, where the old side still has %d pt\n", n, h, old; exit 3 }
        if (a[k + 2] <= new) { printf "%s: not measured: the panel was made %d pt, and the other side has %d\n", n, a[k + 2], new; exit 3 }
        if (b[k] < p[k] + 55) { printf "%s: dropped at %s, the panel is not on the other side of Hyper (%s)\n", n, f, h; bad = 1 }
        if (b[3] < 359 || b[4] < 399) { printf "%s: dropped, the panel is %d by %d, under 360 by 400\n", n, b[3], b[4]; bad = 1 }
        if (b[1] < s[1] + 11 || b[2] < s[2] + 11 || b[1] + b[3] > s[1] + s[3] - 11 || b[2] + b[4] > s[2] + s[4] - 11) {
          printf "%s: dropped at %s, the panel passes the margin of the usable area (%s)\n", n, f, u; bad = 1
        }
        exit bad
      }' || got=$?
    case "$got" in 0) ;; 3) unmeasured=1 ;; *) bad=1 ;; esac
  done
  if [ "$bad" = 1 ]; then return 1; fi
  if [ "$unmeasured" = 1 ]; then return 3; fi
}

# #1243 (5.1): the panel closed by a real click on Hyper fades out before it leaves the screen.
# <folder>/frames.tsv is the sampler's file from before the click (its `# clock` as in
# reset_verdict), <folder>/log.json the panel's notes from then. Green when the panel's window was
# last on screen FADE_MIN_MS to FADE_MAX_MS after Rust closed it: the fade is 140 ms (100 with Reduce
# motion), and one hidden at once is gone within a frame or two. Not measured (3) with no frames or
# no clock. The window's own opacity is not read: only that it stays, then goes.
# Not measured either when the samples cannot tell: a gap in them over FADE_MIN_MS, or sampling that
# ended before FADE_MAX_MS. A slow main thread also delays the window's leaving, so this shows that
# it does not leave at once, not how it looks; the Swift tests hold the motion itself.
FADE_MIN_MS=80
FADE_MAX_MS=500
fade_verdict() { # <folder>
  local d=$1 clock at
  [ -r "$d/frames.tsv" ] || { echo "not measured: no frames at $d (the panel never opened)"; return 3; }
  clock=$(sed -n 's/^# clock \([0-9][0-9]*\)$/\1/p' "$d/frames.tsv" | head -1)
  [ -n "$clock" ] || { echo "not measured: the frames carry no clock"; return 3; }
  at=$(jq -r '[.[] | select(.what == "closed")][0].at // empty' "$d/log.json" 2> /dev/null)
  [ -n "$at" ] || { echo "a real click on Hyper did not close the panel (no note of it)"; return 1; }
  awk -F'\t' -v clock="$clock" -v at="$at" -v least="$FADE_MIN_MS" -v most="$FADE_MAX_MS" '
    /^#/ || NF < 9 { next }
    { n++; end = $1; if ($6 != "-") { seen = 1; last = $1; gone = "" } else if (gone == "") gone = $1 }
    END {
      if (!seen) { print "not measured: the panel is in none of the " n + 0 " frames"; exit 3 }
      stayed = clock + last - at
      if (gone == "" && stayed <= most) { printf "not measured: the frames end %d ms after the close, the panel still on screen\n", stayed; exit 3 }
      if (gone == "") { print "the panel was still on screen in the last frame"; exit 1 }
      if (clock + gone - at < least) { printf "the panel left within %d ms of its close, under %d: it did not fade\n", clock + gone - at, least; exit 1 }
      if (stayed < least) { printf "not measured: no frame from %d to %d ms after the close, when the panel left\n", stayed, clock + gone - at; exit 3 }
      if (stayed > most) { printf "the panel left %d ms after its close, over %d\n", stayed, most; exit 1 }
      printf "on screen for %d ms after its close\n", stayed
    }' "$d/frames.tsv"
}

# AC-6a (5.2, "Hyper moved without a drag"): Reset position glides Hyper to the bottom centre with
# the panel open; Rust places the panel again once the glide is over. <folder>/frames.tsv is the
# sampler's file (`rig-windows frames`, whose `# clock` is the Unix ms of its 0 ms), from before
# Reset position to after it; <folder>/log.json the panel's notes from just before it. Green when
# Rust sent exactly one `place`, no earlier than RESET_EARLY_MS before Hyper's last move (the
# glide's end, from the frames), and in every frame from RESET_SETTLE_MS after that place (the hop's
# 120 ms) the panel is on screen and inside the usable area, at least 10 frames of them. Hyper came
# to rest after the last frame that shows it on its way: a place before that frame is red, and one
# between it and the next, on a Mac that drew none there, is not measured (#1604). Not measured (3)
# either with no frames, no clock or usable area in them, a Hyper that did not glide, or a panel
# that did not lie below Hyper before it (<folder>/before.txt, its side): nothing to hop.
RESET_EARLY_MS=20
RESET_CLOCK_MS=4 # the log's times and the frames' clock are whole ms, read one after the other
RESET_SETTLE_MS=300
reset_verdict() { # <folder>
  local d=$1 places at clock
  [ -r "$d/frames.tsv" ] || { echo "not measured: no frames at $d (the panel never opened)"; return 3; }
  clock=$(sed -n 's/^# clock \([0-9][0-9]*\)$/\1/p' "$d/frames.tsv" | head -1)
  [ -n "$clock" ] || { echo "not measured: the frames carry no clock"; return 3; }
  case "$(cat "$d/before.txt" 2> /dev/null)" in
    below | down_left | down_right) ;;
    *) echo "not measured: the panel lay '$(cat "$d/before.txt" 2> /dev/null)' of Hyper before Reset position, not below it"; return 3 ;;
  esac
  places=$(jq -er '[.[] | select(.what == "place")] | length' "$d/log.json" 2> /dev/null) || places=""
  at=$(jq -r '[.[] | select(.what == "place")][0].at // empty' "$d/log.json" 2> /dev/null)
  awk -F'\t' -v clock="$clock" -v places="$places" -v at="$at" -v early="$RESET_EARLY_MS" -v slack="$RESET_CLOCK_MS" -v settle="$RESET_SETTLE_MS" '
    /^# usable / { split($0, u, " "); ux = u[3]; uy = u[4]; uw = u[5]; uh = u[6]; usable = 1; next }
    /^#/ { next }
    NF < 9 || $2 == "-" { next }
    {
      if (have && ($2 != lx || $3 != ly)) { moves++; last = $1; way = was }
      lx = $2; ly = $3; have = 1; was = $1
      n++; t[n] = clock + $1; px[n] = $6; py[n] = $7; pw[n] = $8; ph[n] = $9
    }
    END {
      if (!usable) { print "not measured: the frames name no usable area"; exit 3 }
      if (moves < 2) { print "not measured: Hyper moved in " moves + 0 " frames: Reset position did not glide it"; exit 3 }
      bad = 0; end = clock + last
      if (places == "") { print "the panel log (GET /rig/panel-log) was not read"; bad = 1 }
      else if (places != 1) { print "Rust placed the panel " places " times after Reset position, not once (AC-6a)"; bad = 1 }
      if (at != "" && at < end - early) {
        if (at < clock + way - slack) { printf "Rust placed the panel %d ms before the glide ended\n", end - at; bad = 1 }
        else unsure = 1
      }
      from = (at != "" ? at : end) + settle
      for (i = 1; i <= n; i++) {
        if (t[i] < from) continue
        seen++
        if (px[i] == "-" || px[i] < ux - 0.5 || py[i] < uy - 0.5 || px[i] + pw[i] > ux + uw + 0.5 || py[i] + ph[i] > uy + uh + 0.5) {
          if (!out++) first = t[i] - clock
        }
      }
      if (seen < 10) { print "only " seen + 0 " frames from " settle " ms after the place, under 10"; bad = 1 }
      if (out) { print "the panel was off screen or outside the usable area in " out " of " seen " frames after the glide, first at " first " ms"; bad = 1 }
      if (!bad && unsure) { printf "not measured: no frame from %d to %d ms, when the glide ended, and Rust placed the panel at %d\n", way, last, at - clock; exit 3 }
      if (!bad) printf "placed once, %d ms after the glide ended; inside the usable area in the %d frames after\n", at - end, seen
      exit bad
    }' "$d/frames.tsv"
}

# Whether Reset position is made again (#1604): only when the Mac drew no frame as the glide ended.
# Any other reason for "not measured" may be the app's own fault, and is kept.
reset_again() { # <reset_verdict's status> <its words>
  [ "$1" = 3 ] && [[ "$2" == "not measured: no frame from "* ]]
}

# R-8, R-26 (5.2): the idle close, with the quiet time <idle ms> a rig build was given
# (HYPERME_RIG_SHEET_IDLE_MS). <folder>: opened.jsonl (a real click on Hyper opened the panel);
# rest-open (still open after the real pointer rested on it for twice the quiet time and one look);
# left-gone (closed within the quiet time and a look after the pointer left); drag-open (still open
# at the drop of a real drag of Hyper longer than the quiet time and a look); log.json, the panel's
# notes from before that drag. Green when all three hold and the notes' first close after the drop
# came at least the quiet time (less IDLE_EARLY_MS) after it: the clock counted from the drop, not
# from before the drag. Not measured (3) without opened.jsonl. Says each fault.
IDLE_EARLY_MS=250
idle_pointer_verdict() { # <folder> <idle ms>
  local d=$1 idle=$2 bad=0 gap
  [ -r "$d/opened.jsonl" ] || { echo "not measured: the panel never opened (no reader, or no Hyper to click)"; return 3; }
  [ -r "$d/rest-open" ] || { echo "the panel closed while the pointer rested on it (R-8)"; bad=1; }
  [ -r "$d/left-gone" ] || { echo "the panel still showed a quiet time and a look after the pointer left it (R-26)"; bad=1; }
  [ -r "$d/drag-open" ] || { echo "the panel closed during a drag longer than the quiet time (R-8)"; bad=1; }
  gap=$(jq -r 'if type != "array" then "unread" else
      ([.[] | select(.what == "drag_ended")] | last) as $drop
      | if $drop == null then "nodrop" else
          ([.[] | select(.what == "closed" and .at >= $drop.at)] | first) as $close
          | if $close == null then "noclose" else ($close.at - $drop.at | floor | tostring) end
        end
    end' "$d/log.json" 2> /dev/null)
  case "$gap" in
    nodrop) echo "no drop of Hyper in the panel log"; bad=1 ;;
    noclose) echo "no close after the drop in the panel log"; bad=1 ;;
    *[!0-9-]* | "" | unread) echo "the panel log (GET /rig/panel-log) was not read"; bad=1 ;;
    *)
      if [ "$gap" -lt $((idle - IDLE_EARLY_MS)) ]; then
        echo "closed $gap ms after the drop, under the quiet time of $idle ms: the idle clock did not count from the drop (R-8)"
        bad=1
      else
        echo "closed $gap ms after the drop (quiet time $idle ms)"
      fi
      ;;
  esac
  return "$bad"
}

# Spec 1037, R-9 (the owner's Q-8, #1087): the command key opens the Commands host before the
# command is sent, and the dictation key never does. <port> and <model> are the Commands host's
# (the scored stand-in's, on a port of its own). <after_fn> and <after_command> are the rig's
# /rig/hits entries ({port, hit}, in order; hit `models` is a warm-up) that came after a real
# press of the dictation key and after a real press of the command key. After the dictation key:
# a model request on any port (the press landed) and no warm-up of the Commands host. After the
# command key: a warm-up of the Commands host before its first request for the command.
warm_verdict() { # <port> <model> <after_fn> <after_command>
  local why
  why=$(jq -nr --argjson p "$1" --arg m "$2" --argjson f "$3" --argjson c "$4" '
    def first(cond): (to_entries | map(select(.value | cond)) | first | .key) // null;
    ($f | first(.hit != "models")) as $fn_landed
    | ($f | first(.port == $p and .hit == "models")) as $fn_warmed
    | ($c | first(.port == $p and .hit == $m)) as $sent
    | ($c | first(.port == $p and .hit == "models")) as $warmed
    | if $fn_landed == null then "the dictation key made no model request: its press did not land"
      elif $fn_warmed != null then "the dictation key warmed the Commands host (Q-8)"
      elif $sent == null then "the command key made no request to the Commands host: its press did not land"
      elif $warmed == null then "the command key did not warm the Commands host"
      elif $warmed > $sent then "the Commands host was warmed after the command was sent"
      else empty end' 2> /dev/null) || { echo "the rig's requests were not read"; return 1; }
  [ -z "$why" ] && return 0
  echo "$why"
  return 1
}

# key_filter_verdict <rounds.tsv of rig/fixture/KeyFilter.swift>: #1559, no click or key lost behind the
# key that ends HyperMe's key filter, no Escape leaked or swallowed after it (`after`), and a filter
# made at once behind another takes its own (`again`). A round left out (the filter went early, a
# press not taken) proves nothing: at least 40 of 48, and 6 of 8 of each Escape round, must count.
# An Escape round that was not clean says what came of its press in the 3 s after its result; whatever
# came, it is red.
key_filter_verdict() {
  [ -r "$1" ] || { echo "#1559: the key filter's rounds were not made"; return 1; }
  awk -F'\t' '
    function arrival(   s) {
      if ($6 == "never") s = "neither reported by the filter nor seen behind it in 3 s"
      else if ($6 == "filter" || $6 == "behind") {
        s = sprintf("came %s ms after its post, %s", $7, $6 == "filter" ? "taken by the filter" : "behind the filters")
        if ($8 > 300 && $7 <= 300) s = s ", its report read at " $8 " ms"
      }
      if (s != "") s = ": " ($1 == "again" ? "its second press " : "") s
      return s ($9 == "yes" ? "; the helper may have dropped the filter" : "")
    }
    NR == 1 || NF < 3 { next }
    $1 == "after" || $1 == "again" { if ($3 == "clean") clean[$1]++; else if ($3 ~ /^left out/) out++; else bad = bad sprintf("; Escape %s, %s (%s)%s", $1, $3, $4, arrival()); next }
    $3 == "taken" { taken++; if ($5 + 0 > slow) slow = $5 + 0; next }
    $3 == "lost" { lost++; by[$1]++; next }
    { out++ }
    END {
      if (lost) { bad = bad sprintf("; %d of %d lost behind the key that ends the filter:", lost, lost + taken); for (k in by) bad = bad " " k " " by[k] }
      if (bad != "") { print "#1559: " substr(bad, 3); exit 1 }
      if (taken < 40 || clean["after"] < 6 || clean["again"] < 6) { printf "#1559: too few rounds: %d taken of 48, %d and %d Escape rounds clean of 8, %d left out\n", taken, clean["after"], clean["again"], out; exit 1 }
      printf "%d clicks and keys behind the key that ends the filter, none lost, the slowest there in %d ms\n", taken, slow
    }' "$1" 2> /dev/null
}
# call_noticed_verdict <log of rig/fixture/CallApp.swift> <lines of examples/call_watch.rs>: spec 1291
# AC-33. Nobody has the microphone before the call app; it is seen within 2 s of having it, is a call
# 30 s after the moment the sensor gives for its start and not before, and is seen to let go within 2 s.
call_noticed_verdict() {
  [ -s "$1" ] || { echo "AC-33: the call app did nothing"; return 1; }
  [ -s "$2" ] || { echo "AC-33: the sensor said nothing"; return 1; }
  awk -F'\t' '
    NR == FNR { at[$1] = $2; next }
    $1 < at["opening"] { before = $2; next }
    !seen && $2 != "-" && $2 != "unreadable" { seen = $1; who = $2 }
    !call && $3 == "call" { call = $1; since = $4 }
    seen && !gone && ($2 == "-" || $2 == "unreadable") { gone = $1; how = $2; after = $3 }
    END {
      if (!at["opened"] || !at["closed"]) bad = "; the call app did not hold the microphone to the end"
      else if (before != "-") bad = "; before it, the sensor said: " (before == "" ? "nothing" : before)
      else if (!seen) bad = "; the call app was never seen"
      else {
        if (seen > at["opened"] + 2000) bad = bad sprintf("; seen %d ms after it had the microphone", seen - at["opened"])
        if (!call) bad = bad "; never a call"
        else if (since !~ /^[0-9]+$/) bad = bad "; a call with no moment for its start"
        else if (call < since + 30000 || call > since + 31500) bad = bad sprintf("; a call after %d ms, not 30 s", call - since)
        if (!gone) bad = bad "; never seen to let go"
        else if (gone < at["closing"]) bad = bad sprintf("; lost (%s) %d ms before it let go", how, at["closing"] - gone)
        else if (gone > at["closed"] + 2000) bad = bad sprintf("; seen to let go %d ms late", gone - at["closed"])
        else if (how != "-" || after != "no") bad = bad "; let go, it said: " how ", " after
      }
      if (bad != "") { print "AC-33: " substr(bad, 3); exit 1 }
      printf "%s: seen %d ms after it started to open the microphone, a call %d ms after its start, seen to let go %d ms after it began to\n", who, seen - at["opening"], call - since, gone - at["closing"]
    }' "$1" "$2" 2> /dev/null
}
# call_rest_verdict <% at rest> <% with sound that starts and stops> <readings meanwhile> <KiB before the
# sensor has a reader, after the rest and after the sounds>: spec 1291 AC-33, the sensor alone, in per
# cent of one core, and the memory it adds, 2 MB at most (spec 1293 AC-10). Fewer than 20 readings in the 30 s of sound (150 starts)
# prove nothing about them. The cost with sounds is said and not judged: no run has given a number to
# set its limit from.
CALL_REST_CPU=0.50
CALL_ADDS_KIB=2048
call_rest_verdict() {
  local number='^[0-9]+(\.[0-9]+)?$' before rest busy bad=0
  read -r before rest busy <<< "${4:-}"
  if ! [[ "$1" =~ $number ]] || ! [[ "$2" =~ $number ]] || ! is_count "$3" || [ "$3" -lt 20 ] \
    || ! is_count "$before" || ! is_count "$rest" || ! is_count "$busy"; then
    echo "not measured: at rest '$1'%, with sound that starts and stops '$2'%, '$3' readings, '${4:-}' KiB"
    return 3
  fi
  echo "the sensor: $1% at rest; $2% with sound that starts and stops, not judged yet ($3 readings in 30 s)"
  awk -v r="$1" -v l="$CALL_REST_CPU" 'BEGIN { exit !(r <= l) }' || { echo "over $CALL_REST_CPU% at rest"; bad=1; }
  echo "it adds $((rest - before)) KiB at rest and $((busy - before)) KiB after the sounds, to $before KiB"
  if [ $((rest - before)) -gt "$CALL_ADDS_KIB" ] || [ $((busy - before)) -gt "$CALL_ADDS_KIB" ]; then
    echo "over $CALL_ADDS_KIB KiB"
    bad=1
  fi
  return "$bad"
}
# sense_reads <samples of the sensor's thread> <starts>: spec 1291. The samples are scripts/rig-thread-time.py's.
# A start is key-down to recording in microseconds, and key-down in milliseconds since 1970. Prints each start's
# microseconds, how many times the sensor read before the recording was there, and how many in the 2 s after
# key-down but later; `-` when its thread was not watched by then, or the main thread was (`main`).
# Growths up to 20 ms apart are one reading. A start's moment is worked out from its end, so 20 ms are allowed on either side.
sense_reads() {
  awk -F'\t' '
    FILENAME == ARGV[1] { if ($1 == "thread") { if (!watched) watched = $2 } else if ($1 != "main") t[++n] = $1; next }
    {
      from = $2 - 20
      ready = $2 + $1 / 1000 + 20
      during = later = last = 0
      for (i = 1; i <= n; i++) {
        if (t[i] < from || t[i] > $2 + 2000) continue
        if (!last || t[i] - last > 20) { if (t[i] <= ready) during++; else later++ }
        last = t[i]
      }
      if (watched && watched <= from) print $1 "\t" during "\t" later
      else print $1 "\t-\t-"
    }' "$1" "$2"
}
# sense_starts_verdict <rows> <sound processes listed>: spec 1291, whether the Mac's sensor of who uses
# the microphone delays a dictation. A row: `with` or `without` it, the start of the app, `first` after
# that launch or `later`, then the three of sense_reads. Written before the first run: with it, the median
# may be 5 ms longer and the 90th percentile 10 ms, and the first after a launch 10 ms at the median, which is
# the upper middle value. It needs 8 launches of each kind, 40 later dictations of each (fewer say
# nothing of a 90th percentile) and 20 processes listed (30 took 12 ms to read by hand). And the sensor
# must have been reading at half of the starts beside it, and at half of the first ones after a launch,
# or the run is at fault: its quick sounds are there to make it read.
SENSE_LATER_MS=5
SENSE_TAIL_MS=10
SENSE_FIRST_MS=10
SENSE_LAUNCHES=8
SENSE_LATER_COUNT=40
# STARTS_AWK: what the two comparisons of a dictation's start share. v[kind, i] are a kind's values from the
# shortest, n[kind] how many there are.
STARTS_AWK='
    function middle(k) { return v[k, int(n[k] / 2) + 1] }
    function ninetieth(k,  i) { i = int(n[k] * 0.9); if (i < n[k] * 0.9) i++; return v[k, i] }
    function longer(what, without, with, limit) {
      printf "%s: %.1f ms without, %.1f with\n", what, without / 1000, with / 1000
      if (with - without > limit * 1000) bad = bad sprintf("; %s is over %d ms longer", what, limit)
    }'
sense_starts_verdict() {
  sort -t "$(printf '\t')" -k4,4n "$1" 2> /dev/null | awk -F'\t' -v listed="${2:-}" -v later="$SENSE_LATER_MS" \
    -v tail="$SENSE_TAIL_MS" -v first="$SENSE_FIRST_MS" -v launches="$SENSE_LAUNCHES" -v rows="$SENSE_LATER_COUNT" "$STARTS_AWK"'
    $4 ~ /^[0-9]+$/ {
      k = $1 " " $3
      v[k, ++n[k]] = $4
      said[k] = said[k] sprintf(" %.1f", $4 / 1000)
      all[$1]++
      if ($4 > 50000) slow[$1]++
      if ($1 == "with" && $5 ~ /^[0-9]+$/) {
        watched++
        if ($5 > 0) during++
        if ($6 > 0) after++
        if ($3 == "first") { firsts++; if ($5 > 0) atfirst++ }
      }
    }
    END {
      print "key-down to recording in ms, " (listed == "" ? "no" : listed) " sound processes listed"
      split("without with", kinds, " ")
      for (i = 1; i <= 2; i++) {
        k = kinds[i]
        printf "%s the sensor: first after a launch%s; later%s; %d of %d over 50 ms\n", k, said[k " first"], said[k " later"], slow[k], all[k]
      }
      printf "the sensor was reading before the recording was there in %d of %d starts, %d of %d of the first after a launch, and after it in %d\n", during, watched, atfirst, firsts, after
      if (n["with first"] < launches || n["without first"] < launches || n["with later"] < rows || n["without later"] < rows || listed + 0 < 20) {
        printf "not measured: it needs %d launches and %d later dictations of each kind, and 20 sound processes\n", launches, rows
        exit 3
      }
      longer("the median", middle("without later"), middle("with later"), later)
      longer("the 90th percentile", ninetieth("without later"), ninetieth("with later"), tail)
      longer("the first after a launch", middle("without first"), middle("with first"), first)
      if (bad != "") { print "a dictation starts later beside the sensor: " substr(bad, 3); exit 1 }
      if (watched < all["with"]) { printf "not measured: the thread of the sensor was watched in %d of %d starts\n", watched, all["with"]; exit 3 }
      if (during * 2 < watched || atfirst * 2 < firsts) {
        printf "not measured: the sensor read at %d of %d starts and at %d of %d of the first after a launch, and it takes half of each: the quick sounds of this run did not make it read, and these times say nothing of what a reading costs\n", during, watched, atfirst, firsts
        exit 3
      }
    }'
}
# busy_rows: #1293, the done dictations with sound of the start that `data_dir` names, in order: the number of
# its recording, the microseconds from the press to recording and the ms the key was held. Both count the
# press's wait for the engine, where a busy Mac may be late too; without it a dictation gives no row.
busy_rows() {
  sql "SELECT d.id || char(9) || (w.wait + m.duration_us) || char(9) || ((w.wait + c.duration_us) / 1000)
    FROM dictations d JOIN trace t ON t.history_id = d.id AND t.kind = 'dictation'
    JOIN (SELECT trace_id, json_extract(fields, '\$.press_wait_us') AS wait FROM span WHERE name = 'dictation') w ON w.trace_id = t.id
    JOIN span m ON m.trace_id = t.id AND m.name = 'mic_start' AND coalesce(json_extract(m.fields, '\$.no_audio'), 0) = 0
    JOIN span c ON c.trace_id = t.id AND c.name = 'capture'
    WHERE d.state = 'done' AND w.wait IS NOT NULL ORDER BY t.started_ms, d.id"
}
# busy_join <with|without> <start> <hundredths of a core> <dictations>: the rows of one start for
# busy_starts_verdict, from its recordings: start, held, the five of rig-tone.py and whose the holes are. With fewer than all of
# them, one row `lost`: a dictation that is not there is never left out in silence.
busy_join() {
  awk -F'\t' -v s="$1" -v n="$2" -v c="$3" -v want="$4" '
    NF == 8 { r++; row[r] = s "\t" n "\t" (r == 1 ? "first" : "later") "\t" $0 "\t" c }
    END { if (r != want) print s "\t" n "\tlost\t" want - r; else for (i = 1; i <= r; i++) print row[i] }'
}
# busy_whose <n> <recording>: whose the holes of a recording of that start are (rig-tone.py), from the app's
# database in `data_dir` and what `call-app hear` left in $work. The recording begins with its first sample:
# the end of `mic_start` less that sample's age then. `unknown` when the other program lost a piece itself.
# What it heard there is kept as busy-<n>-<recording>-heard.wav, for a person to compare.
busy_whose() {
  local rate from at log="$work/heard-$1.tsv"
  read -r rate from <<< "$(sed -n 's/^hearing \([0-9]*\) \([0-9]*\).*/\1 \2/p' "$log")"
  at=$(sql "SELECT t.started_ms + (m.duration_us - coalesce(json_extract(m.fields, '\$.first_sample_ago_us'), 0)) / 1000
    FROM trace t JOIN span m ON m.trace_id = t.id AND m.name = 'mic_start'
    WHERE t.history_id = $2 AND t.kind = 'dictation'")
  if [ -z "$from" ] || [ -z "$at" ]; then echo unknown; return; fi
  at=$(python3 "$root/scripts/rig-tone.py" whose "$data_dir/history/audio/$2.wav" "$log.pcm" "$rate" $((at - from)) \
    "$work/busy-$1-$2-heard.wav" 2>> "$work/busy-tone.txt") || at=unknown
  if grep -q '^lost ' "$log"; then echo unknown; else echo "$at"; fi
}
# busy_over <rows>: a dictation was lost, or the tone is not in a recording.
busy_over() { awk -F'\t' '$3 == "lost" || $7 != 1 { over = 1 } END { exit !over }' "$1"; }
# busy_starts_verdict <rows>: #1293, whether a dictation begun while live text catches up is whole and begins
# on time. Three busy programs stand in for Apple's recognizer, which no hosted Mac has: they take the
# processor as it does, and nothing else it may take. A row, tab separated: `with` or `without` them, the
# start of the app, `first` after that launch or `later`, the press to recording in microseconds, how long the
# key was held in ms, the five of `scripts/rig-tone.py read`, whose the holes are (its `whose`, or `-` with
# none), and the hundredths of a core the busy programs used. Written before the first run:
#   - every dictation done and with sound;
#   - no hole in any recording beside them, and no beginning over 100 ms shorter than it usually is without
#     them: less than a short syllable, by estimate;
#   - the median start at most 20 ms longer, the 90th percentile 50, the median first after a launch 50.
# It needs as many starts as the sensor's comparison, the tone in every recording, no hole without the busy
# programs (or the holes are the rig's own), and two cores used in every start beside them.
# Since its first run, which had one hole on each side, another program hears the same tone: a hole both have
# is the tone's and is only counted, and one that only HyperMe's recording has is red, busy programs or not.
BUSY_LATER_MS=20
BUSY_TAIL_MS=50
BUSY_FIRST_MS=50
BUSY_LOST_MS=100
BUSY_CORES=200
busy_starts_verdict() {
  sort -t "$(printf '\t')" -k4,4n "$1" 2> /dev/null | awk -F'\t' -v later="$BUSY_LATER_MS" -v tail="$BUSY_TAIL_MS" \
    -v first="$BUSY_FIRST_MS" -v most="$BUSY_LOST_MS" -v cores="$BUSY_CORES" -v launches="$SENSE_LAUNCHES" \
    -v rows="$SENSE_LATER_COUNT" "$STARTS_AWK"'
    # The middle of the numbers in list[1..count], and the largest in `largest`.
    function middle_of(list, count,  i, j, t) {
      for (i = 2; i <= count; i++) { t = list[i]; for (j = i - 1; j > 0 && list[j] > t; j--) list[j + 1] = list[j]; list[j + 1] = t }
      largest = list[count]
      return list[int(count / 2) + 1]
    }
    $3 == "lost" { gone[$1] += $4; next }
    NF == 12 && $4 ~ /^[0-9]+$/ {
      k = $1 " " $3
      v[k, ++n[k]] = $4
      said[k] = said[k] sprintf(" %.1f", $4 / 1000)
      all[$1]++
      if ($7 != 1) { toneless++; next }
      # What the key was held for and the recording has not: it begins late, or with silence.
      lost = $5 - $6 + $8
      if ($1 == "with") beside[++b] = lost; else alone[++a] = lost
      if ($9 > 0) {
        marked[$1]++; holes[$1] += $9; silent[$1] += $10
        if ($11 == "app") ours++; else if ($11 == "test") tones++; else holed[$1]++
      }
      if ($1 == "with" && (idle == "" || $12 < idle)) idle = $12
    }
    END {
      print "the press to recording in ms, beside three busy programs on this Mac"
      split("without with", kinds, " ")
      for (i = 1; i <= 2; i++) {
        k = kinds[i]
        printf "%s them: first after a launch%s; later%s; %d of %d recordings with a hole, %d holes, %d ms of silence in them\n", k, said[k " first"], said[k " later"], marked[k], all[k], holes[k], silent[k]
      }
      if (gone["without"]) { printf "not measured: %d dictations were lost without the busy programs\n", gone["without"]; exit 3 }
      if (gone["with"]) { printf "a dictation suffers on a busy Mac: %d were lost whole\n", gone["with"]; exit 1 }
      if (toneless) { printf "not measured: the tone is not in %d of the recordings\n", toneless; exit 3 }
      if (n["with first"] < launches || n["without first"] < launches || n["with later"] < rows || n["without later"] < rows) {
        printf "not measured: it needs %d launches and %d later dictations of each kind\n", launches, rows
        exit 3
      }
      printf "recordings with a hole: %d where the tone itself had stopped, %d where only HyperMe has it, %d not known\n", tones, ours, holed["without"] + holed["with"]
      printf "the busy programs used at least %.1f cores in each start\n", idle / 100
      usual = middle_of(alone, a)
      printf "held and not recorded, ms: median %d and at most %d without", usual, largest
      printf ", median %d", middle_of(beside, b)
      printf " and at most %d with\n", largest
      if (largest - usual > most) bad = bad sprintf("; a recording lost over %d ms of its beginning", most)
      if (ours) bad = bad sprintf("; %d recordings have a hole where another program heard the tone whole", ours)
      if (holed["with"] && !holed["without"]) bad = bad sprintf("; %d recordings have a hole (they are kept, with what the other program heard)", holed["with"])
      longer("the median", middle("without later"), middle("with later"), later)
      longer("the 90th percentile", ninetieth("without later"), ninetieth("with later"), tail)
      longer("the first after a launch", middle("without first"), middle("with first"), first)
      if (bad != "") { print "a dictation suffers on a busy Mac: " substr(bad, 3); exit 1 }
      if (holed["without"]) { print "not measured: recordings have holes without the busy programs too"; exit 3 }
      if (idle < cores) { printf "not measured: it takes %.1f cores used\n", cores / 100; exit 3 }
    }'
}
# #1224 AC-10: a real press of each key (the dictation key, the command key) traced its wait for
# the engine. <waits> is one word a dictation: whole microseconds, or `none`. Exactly two, each
# under 5 s: a stamp on another clock would read as days, or as none.
press_wait_verdict() { # <waits>
  local w n=0
  for w in $1; do
    n=$((n + 1))
    is_count "$w" || { echo "a real key press has no press time: '$1'"; return 1; }
    [ "$w" -le 5000000 ] || { echo "a real key press waited $w us: not the stamp's clock"; return 1; }
  done
  [ "$n" -eq 2 ] || { echo "$n dictations traced of the two real presses"; return 1; }
}

# #1567: a real ⇧↵ on the card that offers it sends the selected text. <seen> is three counts:
# requests with the text before the key, the same after it, and the ↵ presses the app in front got.
include_key_verdict() { # <seen>
  local before after leaked extra n
  read -r before after leaked extra <<< "$1"
  for n in "$before" "$after" "$leaked"; do
    if ! is_count "$n" || [ -n "$extra" ]; then
      echo "the requests or the keys were not read: '${1:-nothing}'"
      return 1
    fi
  done
  [ "$before" -eq 0 ] || { echo "the selected text was sent $before time(s) before the key"; return 1; }
  [ "$after" -ge 1 ] || { echo "a real shift-return did not send the selected text"; return 1; }
  [ "$leaked" -eq 0 ] || { echo "the app in front got the key too"; return 1; }
}

# #1061: Home opened from a saved place off the display lies wholly on it, moved the least: its
# saved <kept> `y width height` unchanged. <frame> is the gesture helper's `frame` line: Home's
# window then the main display, `x y width height` each.
home_on_screen_verdict() { # <frame> <kept>
  local x y w h dx dy dw dh extra ky kw kh n
  read -r x y w h dx dy dw dh extra <<< "$1"
  read -r ky kw kh <<< "$2"
  for n in "$x" "$y" "$w" "$h" "$dx" "$dy" "$dw" "$dh"; do
    if ! [[ "$n" =~ ^-?[0-9]+$ ]] || [ -n "$extra" ]; then
      echo "Home's frame could not be read: ${1:-nothing}"
      return 1
    fi
  done
  if [ "$x" -lt "$dx" ] || [ "$y" -lt "$dy" ] || [ $((x + w)) -gt $((dx + dw)) ] \
    || [ $((y + h)) -gt $((dy + dh)) ]; then
    echo "Home at $x,$y ${w}x$h is not wholly on the display $dx,$dy ${dw}x$dh"
    return 1
  fi
  if [ "$y" != "$ky" ] || [ "$w" != "$kw" ] || [ "$h" != "$kh" ]; then
    echo "Home at $x,$y ${w}x$h moved more than it must: its y and size were $ky ${kw}x$kh"
    return 1
  fi
  echo "Home at $x,$y ${w}x$h on the display $dx,$dy ${dw}x$dh"
}

# A check's line in the report, from its verdict's <status> and <why>: 0 `ok`, 3 not measured,
# anything else `not ok` with the reason. Not measured is TAP's skip, which the ledger reads as not
# run (scripts/rig-ledger.sh) and live_verdict as red (AC-8b-1).
report_measured() { # <check> <status> <why>
  case "$2" in
    0)
      ok "$1"
      # A passing check's numbers (the soak's growth, idle, key-down) stay in the report.
      if [ -n "$3" ]; then while read -r l; do say "#   $l"; done <<< "$3"; fi
      ;;
    # live_close turns the run's exit non-zero for it, through live_verdict, except soak, idle and
    # budgets on a run started with --no-soak (issue 1156).
    3) say "ok $1 # SKIP $(echo "$3" | tr '\n' ' ' | sed 's/ *$//')" ;;
    *) not_ok "$1" "$3" ;;
  esac
}

# --- Spec 1049 slice 5: the panel and the keyboard, and the ask box (run 2e, AC-9, AC-10, #1107) -
# Each reads the folder run 2e kept: trees (*.jsonl, from the accessibility reader), the fixture's
# state lines (*.state) and the keys it received (keys.txt). Not measured when the panel never
# opened (no reader, or no Hyper to click); red for anything read that is wrong or missing.

# state_of <state file> <field>: one field of a fixture state line (active, key, sel, text …).
state_of() { sed -n "s/.* $2=\\([^ ]*\\).*/\\1/p" "$1" 2> /dev/null | head -1; }
# in_front <state file>: the fixture active and its window key.
in_front() { [ "$(state_of "$1" active)" = 1 ] && [ "$(state_of "$1" key)" = 1 ]; }
# box_value <tree>, box_has_cursor <tree>: the ask box's text, and whether it has the cursor.
box_value() { jq -r 'select(.id == "ask") | (.value // "") | tostring' "$1" 2> /dev/null | head -1; }
box_has_cursor() { jq -e 'select(.id == "ask" and .focused == true)' "$1" > /dev/null 2>&1; }
# got_key <keys.txt> <code>: the fixture received that virtual key.
got_key() { grep -qx "keydown code=$2" "$1" 2> /dev/null; }

# panel_focus_stays_verdict <folder>: AC-9: with the panel open, hovered, and after real ↵ (nothing
# selected), ↓ and Esc, the fixture stays active and key with its caret where it was, and none of
# those keys reach it. Says each fault.
panel_focus_stays_verdict() {
  local d=$1 bad=0 s k
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  [ -s "$d/before.state" ] || { echo "no state line of the fixture before the panel opened"; return 1; }
  for s in open keys after; do
    if ! in_front "$d/$s.state"; then echo "the fixture lost the focus ($s): $(cat "$d/$s.state" 2> /dev/null)"; bad=1; fi
    if [ "$(state_of "$d/$s.state" sel)" != "$(state_of "$d/before.state" sel)" ]; then
      echo "the fixture's caret moved ($s): $(state_of "$d/$s.state" sel), was $(state_of "$d/before.state" sel)"
      bad=1
    fi
  done
  if ! [ -r "$d/keys.txt" ]; then
    echo "no log of the fixture's keys (keys.txt)"
    bad=1
  else
    for k in 125 36 53; do
      if got_key "$d/keys.txt" "$k"; then echo "the panel's key $k reached the fixture"; bad=1; fi
    done
  fi
  return "$bad"
}

# panel_keys_release_verdict <folder>: 5.4: a real letter typed with the panel open reaches the
# fixture and the panel says "Click to choose"; a ↓ after it reaches the fixture too. Says each
# fault.
panel_keys_release_verdict() {
  local d=$1 bad=0
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  [ -r "$d/keys.txt" ] || { echo "no log of the fixture's keys (keys.txt)"; return 1; }
  if ! got_key "$d/keys.txt" 0; then echo "the letter typed with the panel open did not reach the fixture"; bad=1; fi
  if ! got_key "$d/keys.txt" 125; then echo "the ↓ after the letter did not reach the fixture: the panel kept its keys"; bad=1; fi
  if ! panel_has "$d/letgo.jsonl" click-to-choose; then echo "after the letter the panel did not say Click to choose"; bad=1; fi
  return "$bad"
}

# panel_remind_keys_verdict <folder>: spec 1291 AC-13, AC-14 (R-20, R-21, R-23): real ↓ to a to-do,
# ⇧↵ and `2` put it below the line (put), and ⌘Z brings it back (undone); again ⇧↵ and `6` give the
# ask box the cursor (field), "thursday" lands in it (typed), ↵ puts the to-do off to that day
# (thursday) and ⌘Z brings it back (restored); none of these keys reach the fixture. Says each fault.
panel_remind_keys_verdict() {
  local d=$1 bad=0 row n got
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  row=$(panel_row "$d/opened.jsonl" task) || { echo "no to-do in the panel after a click on Hyper"; return 1; }
  for n in menu menu2; do
    if ! jq -e 'select(.role == "AXMenuItem") | .title // "" | select(startswith("In 1 hour"))' "$d/$n.jsonl" > /dev/null 2>&1; then
      echo "a real ⇧↵ on $row did not show the choices ($n)"
      bad=1
    fi
  done
  if ! panel_has "$d/put.jsonl" "back:$row"; then echo "a real 2 did not put $row below the line"; bad=1; fi
  for n in undone restored; do
    if ! panel_has "$d/$n.jsonl" "row:$row" || panel_has "$d/$n.jsonl" "back:$row"; then echo "a real ⌘Z did not bring $row back ($n)"; bad=1; fi
  done
  if ! box_has_cursor "$d/field.jsonl"; then echo "a real 6 did not give the box the cursor"; bad=1; fi
  if [ "$(box_value "$d/typed.jsonl")" != thursday ]; then echo "the box holds '$(box_value "$d/typed.jsonl")', not the day typed"; bad=1; fi
  got=$(panel_text "$d/thursday.jsonl" "back:$row")
  case "$got" in *09:00) ;; *) echo "after ↵ on thursday $row comes back at '$got', not at 09:00"; bad=1 ;; esac
  if ! [ -r "$d/keys.txt" ]; then
    echo "no log of the fixture's keys (keys.txt)"
    bad=1
  elif [ -s "$d/keys.txt" ]; then
    echo "the fixture received the panel's keys: $(tr '\n' ' ' < "$d/keys.txt")"
    bad=1
  fi
  return "$bad"
}

# alert_keys_kept <folder> <moment> <key…>: the alert's words at that moment (<moment>.txt) say it takes
# clicks only, and the keys pressed then reached the fixture (<moment>-keys.txt).
alert_keys_kept() {
  local d=$1 n=$2 bad=0 k
  shift 2
  if ! grep -q "Click to confirm" "$d/$n.txt" 2> /dev/null; then
    echo "$n: the alert is not up, taking clicks only: '$(head -c 200 "$d/$n.txt" 2> /dev/null)'"
    bad=1
  fi
  for k in "$@"; do
    if ! got_key "$d/$n-keys.txt" "$k"; then echo "$n: the key $k did not reach the fixture"; bad=1; fi
  done
  return "$bad"
}
# alert_key_taken <folder>: with the alert holding its keys, a real ↵ joined the meeting (joined) and
# did not reach the fixture (taken-keys.txt).
alert_key_taken() {
  local d=$1 bad=0
  if ! [ -r "$d/taken-keys.txt" ]; then
    echo "no alert that takes ↵: no log of the fixture's keys (taken-keys.txt)"
    return 1
  fi
  if got_key "$d/taken-keys.txt" 36; then echo "the ↵ for the alert reached the fixture"; bad=1; fi
  if [ "$(cat "$d/joined" 2> /dev/null)" != 1 ]; then echo "the ↵ for the alert joined '$(cat "$d/joined" 2> /dev/null)' meetings, not 1"; bad=1; fi
  return "$bad"
}
# meet_state <folder> <moment> <jq condition>: what the rig said of the meeting at that moment holds it.
meet_state() { [ -s "$1/$2.json" ] && jq -e "$3" "$1/$2.json" > /dev/null 2>&1; }
# got_keys <keys.txt> <code>: how many times the fixture received that virtual key.
got_keys() { [ -r "$1" ] || { echo none; return; }; grep -cx "keydown code=$2" "$1"; }
# early_enter_verdict <early> <click> <late>: a card's first half second (docs/UX.md, "keys until you type").
# early and late are event_return's words: the latest the Return can have gone down (ms), what the card says,
# the fixture's Returns, the calendar's new events. The early Return is the fixture's and adds nothing, the card then says to click, and one click adds
# the event; the late one is the card's. An early one past EARLY_ENTER_MS is not measured: the page's clock
# starts a little after the card's own.
EARLY_ENTER_MS=400
early_enter_verdict() {
  local early=$1 click=$2 late=$3 bad=0
  if ! is_count "${early%% *}" || [ "${early%% *}" -gt "$EARLY_ENTER_MS" ]; then
    echo "not measured: no Return within $EARLY_ENTER_MS ms of the card's keys: '$early'"
    return 3
  fi
  if [ "${early#* }" != "click 1 0" ]; then
    echo "early: '$early', not a card to click, a Return for the app and no event"
    bad=1
  fi
  if [ "$click" != 1 ]; then echo "the click on the card added '$click' events, not one"; bad=1; fi
  if ! is_count "${late%% *}" || [ "${late#* }" != "added 0 1" ]; then
    echo "late: '$late', not an event added by the card and no Return for the app"
    bad=1
  fi
  return "$bad"
}
# early_number_verdict <early> <late>: the same for a number (docs/UX.md), on a to-do's card that offers 1:
# number_one's words: the latest the 1 can have gone down (ms), what the card says and the fixture's 1s. The
# early one is the fixture's, and the card keeps its to-do and says to click; the late one is the card's.
early_number_verdict() {
  local early=$1 late=$2 bad=0
  if ! is_count "${early%% *}" || [ "${early%% *}" -gt "$EARLY_ENTER_MS" ]; then
    echo "not measured: no 1 within $EARLY_ENTER_MS ms of the card's keys: '$early'"
    return 3
  fi
  if [ "${early#* }" != "click 1" ]; then echo "early: '$early', not a to-do to click and a 1 for the app"; bad=1; fi
  if ! is_count "${late%% *}" || [ "${late#* }" != "chosen 0" ]; then
    echo "late: '$late', not a choice made on the card and no 1 for the app"
    bad=1
  fi
  return "$bad"
}
# meeting_return_verdict <folder>: spec 1293 AC-4 (R-3, R-52). In each of typed (↵ again and again while
# the card rises), dictated (right after a dictation) and returned (a card that came by itself with nobody
# at the Mac), every real ↵ sent reached the fixture, no stream was asked for and the card was still up.
# yes: another card, with none of that, takes a real ↵ and records, so the others could have. ended: with
# "Call ended" up a real ↵ and Esc reached the fixture, the card stayed, and the meeting closed by itself.
# Says each fault.
meeting_return_verdict() {
  local d=$1 bad=0 n sent got
  [ -r "$d/started" ] || { echo "not measured: the app did not start for the meeting's card"; return 3; }
  for n in typed dictated returned; do
    if ! meet_state "$d" "$n-before" '.card == "Transcribe" and .recording == false'; then
      echo "$n: no Transcribe? was up as the ↵ came: '$(head -c 200 "$d/$n-before.json" 2> /dev/null)'"
      bad=1
    fi
    if ! meet_state "$d" "$n-after" '.card == "Transcribe" and .recording == false and .open == false'; then
      echo "$n: after the ↵ the card is not as it was: '$(head -c 200 "$d/$n-after.json" 2> /dev/null)'"
      bad=1
    fi
    if [ "$(jq -r .asked "$d/$n-before.json" 2> /dev/null)" != "$(jq -r .asked "$d/$n-after.json" 2> /dev/null)" ]; then
      echo "$n: the ↵ asked for a stream"
      bad=1
    fi
    sent=$(cat "$d/$n-sent" 2> /dev/null)
    got=$(got_keys "$d/$n-keys.txt" 36)
    if ! [ "${sent:-0}" -gt 0 ] 2> /dev/null; then echo "$n: no ↵ was sent"; bad=1; fi
    if [ "$got" != "${sent:-0}" ]; then echo "$n: the fixture received $got of ${sent:-no} ↵"; bad=1; fi
  done
  if ! grep -qx pasted "$d/outcome.txt" 2> /dev/null; then echo "dictated: the dictation was not pasted: '$(cat "$d/outcome.txt" 2> /dev/null)'"; bad=1; fi
  if ! meet_state "$d" yes-after '.recording and .open'; then
    echo "yes: a real ↵ on a card that may take it began nothing, so the others prove nothing: '$(head -c 200 "$d/yes-after.json" 2> /dev/null)'"
    bad=1
  fi
  if [ "$(got_keys "$d/yes-keys.txt" 36)" != 0 ]; then echo "yes: the ↵ for the card reached the fixture"; bad=1; fi
  for n in ended-before ended-after; do
    if ! meet_state "$d" "$n" '.card == "CallEnded" and .state == "Closing"'; then
      echo "$n: Call ended is not up: '$(head -c 200 "$d/$n.json" 2> /dev/null)'"
      bad=1
    fi
  done
  for n in 36 53; do
    if [ "$(got_keys "$d/ended-keys.txt" "$n")" != 1 ]; then echo "ended: the key $n did not reach the fixture once"; bad=1; fi
  done
  if ! meet_state "$d" ended-closed '.open == false and .recording == false and .meeting == null'; then
    echo "ended: the meeting did not close by itself after those keys: '$(head -c 200 "$d/ended-closed.json" 2> /dev/null)'"
    bad=1
  fi
  return "$bad"
}
# say_unseen <run> <warnings.log> <started-ms>: spec 1293 R-7. HyperMe writes a warning when macOS says that its
# red sign cannot be seen, as it does for the moment after the sign is first drawn; a recording begins only
# once it can. Says of each how long before a recording that was, or that it came during one. No verdict: the
# red icon alone is enough to go on, and the sign itself is looked at by recording_sign_verdict.
say_unseen() {
  local at start next last n=0
  while IFS=$'\t' read -r at _; do
    n=$((n + 1)) next="" last=""
    while read -r start; do
      if [ "$start" -ge "$at" ]; then
        if [ -z "$next" ] || [ "$start" -lt "$next" ]; then next=$start; fi
      elif [ -z "$last" ] || [ "$start" -gt "$last" ]; then
        last=$start
      fi
    done < <(grep -E '^[0-9]+$' "$3" 2> /dev/null | sort -un)
    # The app looks for a second before it refuses the yes.
    if [ -n "$next" ] && [ $((next - at)) -le 1500 ]; then
      say "#   run $1: the red sign could not be seen yet, $((next - at)) ms before the recording began"
    elif [ -n "$last" ]; then
      say "#   run $1: LOOK: the red sign could not be seen $((at - last)) ms after a recording began"
    else
      say "#   run $1: LOOK: the red sign could not be seen, and no recording's start is known"
    fi
  done < <(grep -F 'the red sign is not on the screen' "$2" 2> /dev/null)
  # With no recording, or no log, there is nothing to say.
  if [ "$n" = 0 ] && [ -e "$2" ] && grep -q "[0-9]" "$3" 2> /dev/null; then say "#   run $1: HyperMe never said that its red sign could not be seen"; fi
}
# recording_sign_verdict <folder>: spec 1293 AC-5 (R-7, R-8), with Hyper hidden: before the yes no sign
# (sign-none); then, over the fixture's window (window) and over it in full screen (full), the sign is on
# the screen, over the fixture and red in a picture of the screen, and the menu-bar icon is red; in both the
# fixture stays active and key, after a real click on the sign too, which opens it (opened). A real Esc is
# the fixture's and the recording goes on. After the end there is neither (sign-gone, icon-gone).
recording_sign_verdict() {
  local d=$1 bad=0 n reds
  [ -r "$d/started" ] || { echo "not measured: the app did not start for the red sign"; return 3; }
  if [ "$(cat "$d/hyper" 2> /dev/null)" != hidden ]; then echo "Hyper was not hidden, so the sign was not seen without it"; bad=1; fi
  if [ "$(cat "$d/sign-none" 2> /dev/null)" != yes ]; then echo "a sign before the yes, or no list of the windows"; bad=1; fi
  if ! grep -qx fullscreen "$d/fullscreen.txt" 2> /dev/null; then echo "the fixture did not go into full screen"; bad=1; fi
  for n in window full; do
    if ! meet_state "$d" "$n" '.recording and .open'; then echo "$n: nothing was recorded: '$(head -c 200 "$d/$n.json" 2> /dev/null)'"; bad=1; fi
    if [ "$(cat "$d/$n-over" 2> /dev/null)" != yes ]; then echo "$n: the sign is not on the screen, over the fixture"; bad=1; fi
    reds=$(cat "$d/$n-reds" 2> /dev/null)
    if ! [ "${reds:-0}" -ge 60 ] 2> /dev/null; then echo "$n: the screen shows ${reds:-no picture} red where the sign is"; bad=1; fi
    if [ "$(cat "$d/$n-icon" 2> /dev/null)" != red ]; then echo "$n: the menu-bar icon is not red"; bad=1; fi
    if [ "$(cat "$d/$n-opened" 2> /dev/null)" != yes ]; then echo "$n: a real click did not open the sign"; bad=1; fi
    if [ "$(got_keys "$d/$n-keys.txt" 53)" != 1 ]; then echo "$n: the real Esc did not reach the fixture once"; bad=1; fi
    if ! meet_state "$d" "$n-after" '.recording and .open and .state == "Recording"'; then
      echo "$n: after the click and Esc it does not record: '$(head -c 200 "$d/$n-after.json" 2> /dev/null)'"
      bad=1
    fi
    for reds in "$n" "$n-clicked"; do
      if ! in_front "$d/$reds.state"; then echo "$reds: the fixture lost the focus: $(cat "$d/$reds.state" 2> /dev/null)"; bad=1; fi
    done
  done
  if ! meet_state "$d" end '.open == false and .recording == false'; then echo "it was not stopped"; bad=1; fi
  if [ "$(cat "$d/sign-gone" 2> /dev/null)" != yes ]; then echo "the sign stays after the end"; bad=1; fi
  if [ "$(cat "$d/icon-gone" 2> /dev/null)" != yes ]; then echo "the icon stays red after the end"; bad=1; fi
  return "$bad"
}
# first_key_verdict <folder>: spec 1291 AC-7 (R-13): with nobody there, a real ↵ and Esc reach the
# fixture and leave the alert up (alone); once a key was the first touch, ↵ still does (keyed); after
# a pointer first, ↵ is the alert's. No meeting is joined before that (early). Says each fault.
first_key_verdict() {
  local d=$1 bad=0
  [ -r "$d/started" ] || { echo "not measured: the app did not start for the alerts"; return 3; }
  alert_keys_kept "$d" alone 36 53 || bad=1
  alert_keys_kept "$d" keyed 36 || bad=1
  if [ "$(cat "$d/early" 2> /dev/null)" != 0 ]; then echo "a key joined a meeting with nobody there"; bad=1; fi
  alert_key_taken "$d" || bad=1
  return "$bad"
}
# enter_after_dictation_verdict <folder>: spec 1291 AC-35 (R-13): a meeting's time to join came during a
# dictation: the words were pasted (outcome.txt), and the real ↵ after them reached the fixture and
# joined nothing (after, early); 40 s later another alert takes ↵. Says each fault.
enter_after_dictation_verdict() {
  local d=$1 bad=0
  [ -r "$d/started" ] || { echo "not measured: the app did not start for the alerts"; return 3; }
  if ! grep -qx pasted "$d/outcome.txt" 2> /dev/null; then echo "the dictation was not pasted: '$(cat "$d/outcome.txt" 2> /dev/null)'"; bad=1; fi
  alert_keys_kept "$d" after 36 || bad=1
  if [ "$(cat "$d/early" 2> /dev/null)" != 0 ]; then echo "the ↵ after the dictation joined the meeting"; bad=1; fi
  alert_key_taken "$d" || bad=1
  return "$bad"
}
# later_digits_verdict <folder>: spec 1291 AC-20 (R-24): with an alert that holds its keys, a real 2 before
# ⌘K reaches the fixture (before). On another, a real ⌘K opens the choices and stays the alert's (opened);
# then a letter closes them, and both it and the 2 after it reach the fixture (letter), with nothing put
# off (kept). On a third, ⌘K, Esc, ⌘K and 2 are all the alert's (taken) and put the to-do off an hour
# (moved, in seconds). Says each fault.
later_digits_verdict() {
  local d=$1 bad=0 k
  [ -r "$d/started" ] || { echo "not measured: the app did not start for the alerts"; return 3; }
  alert_keys_kept "$d" before 19 || bad=1
  if ! grep -q "In 1 hour" "$d/opened.txt" 2> /dev/null; then echo "a real ⌘K did not open the choices: '$(head -c 200 "$d/opened.txt" 2> /dev/null)'"; bad=1; fi
  alert_keys_kept "$d" letter 0 19 || bad=1
  if grep -q "In 1 hour" "$d/letter.txt" 2> /dev/null; then echo "the choices are still open after the letter"; bad=1; fi
  if [ "$(cat "$d/kept" 2> /dev/null)" != yes ]; then echo "the 2 after the letter put the to-do off"; bad=1; fi
  for k in "opened 40" "taken 40" "taken 53" "taken 19"; do
    if ! [ -r "$d/${k% *}-keys.txt" ]; then
      echo "no log of the fixture's keys (${k% *}-keys.txt)"
      bad=1
    elif got_key "$d/${k% *}-keys.txt" "${k#* }"; then
      echo "${k% *}: the alert's key ${k#* } reached the fixture"
      bad=1
    fi
  done
  moved_an_hour "$d" "⌘K and 2" || bad=1
  return "$bad"
}
# moved_an_hour <folder> <what did it>: the to-do was put off an hour (moved, in seconds).
moved_an_hour() {
  local moved
  moved=$(cat "$1/moved" 2> /dev/null)
  case "$moved" in "" | *[!0-9]*) moved=0 ;; esac
  [ "$moved" -lt 3500 ] || [ "$moved" -gt 3700 ] || return 0
  echo "$2 put the to-do off by '$(cat "$1/moved" 2> /dev/null)' s, not an hour"
  return 1
}
# later_pick_verdict <folder>: spec 1291 AC-20 (R-24): with the choices open (opened), a real click on
# "In 1 hour" puts the to-do off an hour (moved) and leaves the fixture in front (after). Says each fault.
later_pick_verdict() {
  local d=$1 bad=0
  [ -r "$d/started" ] || { echo "not measured: the app did not start for the alerts"; return 3; }
  if ! grep -q "In 1 hour" "$d/opened.txt" 2> /dev/null; then echo "a real ⌘K did not open the choices: '$(head -c 200 "$d/opened.txt" 2> /dev/null)'"; bad=1; fi
  moved_an_hour "$d" "a real click on In 1 hour" || bad=1
  if ! in_front "$d/after.state"; then echo "the fixture lost the focus: $(cat "$d/after.state" 2> /dev/null)"; bad=1; fi
  return "$bad"
}
# later_elsewhere_verdict <folder>: spec 1291 AC-20 (R-24): with the choices open (opened), a real click in
# the fixture's field closes them and leaves the alert up, taking clicks only (after), puts nothing off
# (kept), and reaches the fixture: its caret leaves the start of its text. Says each fault.
later_elsewhere_verdict() {
  local d=$1 bad=0
  [ -r "$d/started" ] || { echo "not measured: the app did not start for the alerts"; return 3; }
  if ! grep -q "In 1 hour" "$d/opened.txt" 2> /dev/null; then echo "a real ⌘K did not open the choices: '$(head -c 200 "$d/opened.txt" 2> /dev/null)'"; bad=1; fi
  # Without it the choices rightly stay, and what follows would say nothing of the app.
  if [ "$(cat "$d/clicked" 2> /dev/null)" != yes ]; then
    echo "the check made no click into the fixture: $(cat "$d/clicked" 2> /dev/null)"
    return 1
  fi
  if grep -q "In 1 hour" "$d/after.txt" 2> /dev/null; then echo "the choices are still open after the click"; bad=1; fi
  alert_keys_kept "$d" after || bad=1
  if [ "$(cat "$d/kept" 2> /dev/null)" != yes ]; then echo "the click put the to-do off"; bad=1; fi
  if [ "$(state_of "$d/before.state" sel)" != 0,0 ]; then echo "the caret was not at the start before the click: $(cat "$d/before.state" 2> /dev/null)"; bad=1; fi
  case "$(state_of "$d/after.state" sel)" in
    "" | 0,0) echo "the click did not reach the fixture's field: $(cat "$d/after.state" 2> /dev/null)"; bad=1 ;;
  esac
  return "$bad"
}

# done_card_held_verdict <folder>: #1361, AC-3, AC-4, AC-4a. The Done card shows its keys (held). With a real
# pointer on it, it is up
# 13 s later (on), its line stopped (stopped); a real ⌘Z then reaches the fixture (on-keys) and undoes
# nothing (kept, up); the pointer off, it leaves (left). One that rises under a pointer that rests there
# leaves in its 10 s (still, in seconds). Says each fault.
done_card_held_verdict() {
  local d=$1 bad=0 still
  [ -r "$d/started" ] || { echo "not measured: the app did not start for the alerts"; return 3; }
  if [ "$(cat "$d/held" 2> /dev/null)" != yes ]; then echo "the card never held ⌘Z, so nothing shows that it let it go"; bad=1; fi
  if ! grep -q "Put off to" "$d/on.txt" 2> /dev/null; then echo "the card did not wait for the pointer on it: '$(head -c 200 "$d/on.txt" 2> /dev/null)'"; bad=1; fi
  if [ "$(cat "$d/stopped" 2> /dev/null)" != yes ]; then echo "its line did not stop"; bad=1; fi
  if ! got_key "$d/on-keys.txt" 6; then echo "after 10 s a real ⌘Z did not reach the fixture"; bad=1; fi
  if [ "$(cat "$d/kept" 2> /dev/null)" != yes ]; then echo "after 10 s ⌘Z still undid the put-off"; bad=1; fi
  if [ "$(cat "$d/up" 2> /dev/null)" != yes ]; then echo "the card went with that ⌘Z, the pointer still on it"; bad=1; fi
  if [ "$(cat "$d/left" 2> /dev/null)" != yes ]; then echo "the card did not leave 15 s after the pointer"; bad=1; fi
  still=$(cat "$d/still" 2> /dev/null)
  case "$still" in "" | *[!0-9]*) echo "no second Done card under the pointer that rests"; return 1 ;; esac
  if [ "$still" -lt 7 ] || [ "$still" -gt 14 ]; then echo "under a pointer that rests the card left after $still s, not 10"; bad=1; fi
  return "$bad"
}

# undo_after_dictation_verdict <folder>: #1361, AC-5. The Done card held ⌘Z (held); after a dictation that
# was pasted (outcome) the card showed no ⌘Z (shown), a real one reached the fixture (after-keys) and undid
# nothing (kept), and the card was still up (up). Says each fault.
undo_after_dictation_verdict() {
  local d=$1 bad=0
  [ -r "$d/started" ] || { echo "not measured: the app did not start for the alerts"; return 3; }
  if [ "$(cat "$d/held" 2> /dev/null)" != yes ]; then echo "the card never held ⌘Z, so nothing shows that it let it go"; bad=1; fi
  if [ "$(cat "$d/outcome.txt" 2> /dev/null)" != pasted ]; then echo "the dictation was not pasted: '$(head -c 80 "$d/outcome.txt" 2> /dev/null)'"; bad=1; fi
  if [ -e "$d/shown" ]; then echo "after the dictation the card still shows ⌘Z"; bad=1; fi
  if ! got_key "$d/after-keys.txt" 6; then echo "after a dictation a real ⌘Z did not reach the fixture"; bad=1; fi
  if [ "$(cat "$d/kept" 2> /dev/null)" != yes ]; then echo "after a dictation ⌘Z undid the put-off"; bad=1; fi
  if [ "$(cat "$d/up" 2> /dev/null)" != yes ]; then echo "the card was gone after the dictation and ⌘Z"; bad=1; fi
  return "$bad"
}

# panel_ask_box_cursor_verdict <folder>: AC-10, #1107: a click in the ask box gives it the cursor;
# two letters land in it, not in the fixture; ⌘2 shows Chat with the text and the cursor kept; Tab
# and ⌘4 change nothing; Esc lets the box go (text kept, the fixture key again); a second Esc
# closes the panel; after three closes and opens the box still takes the cursor. Says each fault.
panel_ask_box_cursor_verdict() {
  local d=$1 bad=0 f k n
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  panel_has "$d/opened.jsonl" ask || { echo "no ask box (id ask) in the panel"; return 1; }
  if ! box_has_cursor "$d/focused.jsonl"; then echo "a click in the ask box did not give it the cursor"; bad=1; fi
  for f in typed chat tab cmd4; do
    if [ "$(box_value "$d/$f.jsonl")" != aa ]; then echo "the box says '$(box_value "$d/$f.jsonl")' ($f), not aa"; bad=1; fi
    if ! box_has_cursor "$d/$f.jsonl"; then echo "the box lost the cursor ($f)"; bad=1; fi
  done
  for f in chat tab cmd4; do
    if [ "$(panel_shown_tab "$d/$f.jsonl")" != tab:chat ]; then echo "the tab shown is '$(panel_shown_tab "$d/$f.jsonl")' ($f), not Chat"; bad=1; fi
  done
  if ! [ -r "$d/keys.txt" ]; then
    echo "no log of the fixture's keys (keys.txt)"
    bad=1
  else
    for k in 0 19 48 21; do
      if got_key "$d/keys.txt" "$k"; then echo "key $k typed in the box reached the fixture"; bad=1; fi
    done
  fi
  if box_has_cursor "$d/released.jsonl" || ! [ -s "$d/released.jsonl" ]; then echo "the box kept the cursor after Esc (or no tree was read)"; bad=1; fi
  if [ "$(box_value "$d/released.jsonl")" != aa ]; then echo "after Esc the box says '$(box_value "$d/released.jsonl")', not aa"; bad=1; fi
  if ! in_front "$d/released.state"; then echo "after Esc in the box the fixture is not key: $(cat "$d/released.state" 2> /dev/null)"; bad=1; fi
  if [ "$(cat "$d/gone" 2> /dev/null)" != yes ]; then echo "a second Esc did not close the panel"; bad=1; fi
  for n in 1 2 3; do
    if ! box_has_cursor "$d/cycle-$n.jsonl"; then echo "after $n closes and opens the box did not take the cursor"; bad=1; fi
  done
  return "$bad"
}

# panel_esc_back_verdict <folder>: #1107: ⌥Space opens the panel with the cursor in the box; after
# Esc, a real letter lands in the fixture's field (its text one longer, the fixture key). Says
# each fault.
panel_esc_back_verdict() {
  local d=$1 bad=0 before after
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no panel after a real ⌥Space (no reader, or the shortcut did not open it)"; return 3; }
  if ! box_has_cursor "$d/opened.jsonl"; then echo "⌥Space opened the panel without the cursor in the box"; bad=1; fi
  if ! in_front "$d/after.state"; then echo "after Esc the fixture is not key: $(cat "$d/after.state" 2> /dev/null)"; bad=1; fi
  before=$(state_of "$d/before.state" text)
  after=$(state_of "$d/after.state" text)
  if ! [ "${before:-x}" -ge 0 ] 2> /dev/null || [ "${after:-}" != $((before + 1)) ]; then
    echo "the letter typed after Esc did not land in the fixture's field (its text ${before:-unread}, then ${after:-unread})"
    bad=1
  fi
  if ! got_key "$d/keys.txt" 0; then echo "the fixture did not receive the letter typed after Esc"; bad=1; fi
  return "$bad"
}

# ask_keys_verdict <folder>: spec 507 AC-33, AC-34, AC-75: the question card and real keys. The
# fixture's text counts the letters that reached it; told-<moment>.txt is what the agent had been
# told by then, a line a call. Says each fault.
ask_keys_verdict() {
  local d=$1 bad=0 was now want f
  [ -e "$d/asked" ] || { echo "not measured: no question card on the pill: $(cat "$d/why.txt" 2> /dev/null)"; return 3; }
  for f in clicked-1 clicked-2 clicked-3; do
    if [ "$(cat "$d/$f" 2> /dev/null)" != yes ]; then echo "a real click did not give the card the keyboard ($f)"; bad=1; fi
  done
  # Without it the card rightly keeps the keyboard, and what follows would say nothing of the app.
  if [ "$(cat "$d/clicked-back" 2> /dev/null)" != yes ]; then
    echo "the check made no click back into the fixture: $(cat "$d/clicked-back" 2> /dev/null)"
    return 1
  fi
  if ! in_front "$d/back.state"; then echo "the card kept the keyboard after a real click in the fixture: $(cat "$d/back.state" 2> /dev/null)"; bad=1; fi
  was=$(state_of "$d/start.state" text)
  # <moment>:<letters in the fixture by then>
  for want in unclicked:2 answered:2 next:3 left:4 after:5; do
    f=${want%:*}
    now=$(state_of "$d/$f.state" text)
    if ! [ "${was:-x}" -ge 0 ] 2> /dev/null || [ "${now:-}" != $((was + ${want#*:})) ]; then
      echo "the fixture's field holds ${now:-unread} letters ($f), not ${want#*:} more than ${was:-unread}"
      bad=1
    fi
    if ! in_front "$d/$f.state"; then echo "the fixture is not key ($f): $(cat "$d/$f.state" 2> /dev/null)"; bad=1; fi
  done
  if [ -s "$d/told-unclicked.txt" ]; then echo "keys typed into the fixture answered: $(cat "$d/told-unclicked.txt")"; bad=1; fi
  if ! grep -qF '\"Which day suits you?\":\"Monday\"' "$d/told-answered.txt" 2> /dev/null; then
    echo "after the click 1, a 2 at once and ↵ the agent was told: $(cat "$d/told-answered.txt" 2> /dev/null)"
    bad=1
  fi
  if [ "$(grep -c . "$d/told-next.txt" 2> /dev/null)" != 1 ]; then echo "a key answered the next card without a click: $(cat "$d/told-next.txt" 2> /dev/null)"; bad=1; fi
  if [ "$(grep -c . "$d/told-left.txt" 2> /dev/null)" != 1 ]; then echo "a key answered after a click back into the fixture: $(cat "$d/told-left.txt" 2> /dev/null)"; bad=1; fi
  if ! grep -qF '["mcp__own__look",true,' "$d/told-after.txt" 2> /dev/null; then echo "A did not allow the call: $(cat "$d/told-after.txt" 2> /dev/null)"; bad=1; fi
  return "$bad"
}

# Spec 507: a real Esc and a deep task's cards (run 2i). Each check below runs with the fixture in front
# and prints why it failed. An Esc that never came must not pass, so each first sees that this copy
# holds the card's Esc (card_holds_esc), and real_esc_verdict counts the ones the fixture got.
# card_holds_esc: the card's hint shows, with its Esc. A copy that holds no keys says "Keys need
# Accessibility", and a card that let them go hides it (DraftPanel.svelte) or, for a question, names no Esc.
card_holds_esc() {
  [ "$(js pill "const h = document.querySelector('#draft-panel .hint.shown'); return !!h && h.textContent.includes('esc ')")" = true ]
}
real_esc() { "$gesture" key escape hid; }
# deep_running_with_esc: deep_running, whose card then holds Esc. Prints why not.
deep_running_with_esc() {
  local why
  why=$(deep_running)
  if [ -z "$why" ] && ! until_n 5 card_holds_esc; then why="the running card holds no Esc, so this proves nothing: $(pill_text)"; fi
  echo "$why"
}
# esc_left_the_run: two seconds after an Esc meant for the app in front the run lives. Prints why not.
esc_left_the_run() {
  sleep 2
  if deep_quiet || ! pill_button "Stop"; then echo "Esc stopped the run: $(pill_text)"; fi
}

# AC-46: a real Esc stops the run; a second one leaves the quick draft that came back.
deep_draft_esc_key_stops() {
  local why mark
  mark=$(record_count)
  why=$(deep_running_with_esc)
  if [ -z "$why" ]; then
    if ! real_esc; then
      why="the gesture helper pressed no Esc"
    elif ! until_n 5 deep_back; then
      why="the quick draft is not back after Esc: $(pill_text)"
    else
      real_esc || why="the gesture helper pressed no second Esc"
      sleep 1
      deep_back || why="${why:-a second Esc took the quick draft: $(pill_text)}"
    fi
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  echo "$why"
}

# R-45: after a dictation the running card, which stayed on the pill, holds no keys: a real Esc, meant
# for the app he is in, does not stop the run. (One that left the pill and came back is held by
# deep_draft_esc_after_another_card_leaves_the_run.)
deep_draft_esc_after_a_dictation_leaves_the_run() {
  local why mark was
  mark=$(record_count)
  why=$(deep_running_with_esc)
  if [ -z "$why" ]; then
    was=$(newest_done)
    if ! press || ! until_n 60 newer_done "${was:-0}" || ! until_n 20 not_dictating || ! until_n 20 pill_button "Stop"; then
      why="no running card after a dictation: $(pill_text)"
    elif ! real_esc; then
      why="the gesture helper pressed no Esc"
    else
      why=$(esc_left_the_run)
    fi
    press_pill "Stop"
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  echo "$why"
}

# R-45: another card takes the running card's place, and closing it brings the running card back,
# which holds no keys: a real Esc does not stop the run.
deep_draft_esc_after_another_card_leaves_the_run() {
  local why mark
  mark=$(record_count)
  why=$(deep_running_with_esc)
  if [ -z "$why" ]; then
    invoke park sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
    answer park > /dev/null
    until_n 10 pill_no_stop || why="the question's card did not take the running card's place: $(pill_text)"
  fi
  if [ -z "$why" ]; then
    clear_pill
    if ! until_n 10 pill_button "Stop"; then
      why="the running card did not come back: $(pill_text)"
    elif ! real_esc; then
      why="the gesture helper pressed no Esc"
    else
      why=$(esc_left_the_run)
    fi
    press_pill "Stop"
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  echo "$why"
}

# R-20, R-27a: a real Esc, before any click, refuses the ask and leaves the run going; a second
# one is meant for the app in front.
deep_ask_esc_key_answers_only_the_ask() {
  local why mark
  mark=$(record_count)
  rm -f "$(deep_agent)/told"
  why=$(deep_run "$(jq -cn --argjson calls "$(looks '{"query":"slide sizes"}')" --argjson late "$deep_late" '[{calls: $calls}, $late]')")
  why="${why:-$(ask_up "slide sizes")}"
  if [ -z "$why" ] && ! until_n 5 card_holds_esc; then why="the question card holds no Esc, so this proves nothing: $(pill_text)"; fi
  if [ -z "$why" ]; then
    sleep 1
    if ! real_esc; then
      why="the gesture helper pressed no Esc"
    elif ! until_n 5 deep_told_has 1 '["mcp__own__look",false,'; then
      why="Esc did not refuse the ask: $(deep_told 1)"
    elif ! until_n 5 ask_gone; then
      why="the ask stayed after its answer: $(pill_text)"
    else
      real_esc || why="the gesture helper pressed no second Esc"
      sleep 1
      if deep_quiet || ! pill_button "Stop"; then why="${why:-Esc stopped the run: $(pill_text)}"; fi
    fi
  fi
  ask_ends "$why" "$mark"
}

# R-20, R-31a: the agent asks while the user dictates into another app. The Esc is the dictation's: it
# cancels that and nothing else, and the ask shows once it is over.
deep_ask_during_a_dictation_leaves_its_esc() {
  local why mark was
  mark=$(record_count)
  was=$(newest_done)
  rm -f "$(deep_agent)/told"
  why=$(deep_run_begins "$(jq -cn --argjson calls "$(looks '{"query":"slide sizes"}')" --argjson reply "$deep_reply" '[{wait_ms: 4000, calls: $calls}, $reply]')")
  if [ -z "$why" ]; then
    why=$(deep_hold)
    if [ -z "$why" ] && ! until_fast 30 dictating; then why="no dictation 3 s after the press"; fi
    # Past the four seconds, and some of the card's own, so the ask is there and not on the screen.
    sleep 6
    if [ -z "$why" ] && ! dictating; then why="not measured: the dictation ended before the Esc"; fi
    if ! ask_gone; then why="${why:-the ask came over the dictation}"; fi
    if [ -z "$why" ] && ! real_esc; then why="the gesture helper pressed no Esc"; fi
    # The key is held for 10 s: a dictation that its end stopped, and not the Esc, is written, which
    # the look below finds. That is the proof that the Esc came: the card's own keys prove nothing
    # here, since a card drawn within half a second of a key (TYPING_GRACE) holds none.
    if [ -z "$why" ] && ! until_n 6 not_dictating; then why="Esc did not cancel the dictation"; fi
    if deep_quiet; then why="${why:-Esc stopped the run}"; fi
    if [ -n "$(deep_told 1)" ]; then why="${why:-Esc answered the ask: $(deep_told 1)}"; fi
  fi
  why="${why:-$(ask_up "slide sizes")}"
  if [ -z "$why" ]; then
    if newer_done "${was:-0}"; then why="the cancelled dictation was written"; fi
    sleep 1
    press_pill "Refuse"
    until_n 10 deep_told_has 1 '["mcp__own__look",false,' || why="${why:-Refuse did not answer it: $(deep_told 1)}"
  fi
  ask_ends "$why" "$mark"
}

# real_esc_verdict <folder>: one of the checks above, by what run 2i kept of it: `ran`, why.txt (what
# it printed) and keys.txt (each key the fixture received meanwhile). In each, exactly one Esc is the
# app in front's: none means that it never came or that the card took it. The run's own why.txt, one
# folder up, says why no check ran; <folder> may not exist then.
real_esc_verdict() {
  local got
  if ! [ -e "$1/ran" ]; then echo "the check did not run: $(cat "$(dirname "$1")/why.txt" 2> /dev/null)"; return 1; fi
  if [ -s "$1/why.txt" ] && grep -q . "$1/why.txt"; then cat "$1/why.txt"; return 1; fi
  got=$(grep -cx 'keydown code=53' "$1/keys.txt" 2> /dev/null || true)
  if [ "$got" != 1 ]; then echo "the app in front received '$got' Esc, not 1"; return 1; fi
}

# R-4a: a real 2 on the start card chooses the second project, and a real ↵ right after it, inside half a
# second, is that same card's: the run starts there. Prints why not.
deep_start_enter_after_a_project() {
  local why mark at took="" file="${data_dir:-$work/data}/config.toml" dir="$work/$deep_place"
  mark=$(record_count)
  mkdir -p "$dir/second"
  deep_projects "$file" "$(deep_project Sample "$dir/project"), $(deep_project Handbook "$dir/second")"
  deep_turns "[$deep_reply]"
  why=$(deep_card "Runs in your Claude Code")
  if [ -z "$why" ]; then
    front
    sleep 1
    # The ↵ waits for the card to name the second project; too late for one, the first project again.
    for _ in 1 2 3 4 5 6; do
      "$gesture" key 1 hid
      sleep 1
      at=$(now_ms)
      "$gesture" key 2 hid
      for _ in 1 2 3 4 5; do if page_has pill "Deep task · Handbook"; then break; fi; done
      if [ $(($(now_ms) - at)) -gt $((EARLY_ENTER_MS - 100)) ]; then continue; fi
      "$gesture" key return hid
      took=$(($(now_ms) - at - 120)) # The helper ends 120 ms after its key-down, at the least.
      break
    done
    if [ -z "$took" ] || [ "$took" -gt "$EARLY_ENTER_MS" ]; then
      why="not measured: no ↵ within $EARLY_ENTER_MS ms of the 2 (${took:-never in time})"
    elif ! until_n 30 deep_landed; then
      why="a ↵ right after the 2 started nothing: $(pill_text)"
    elif ! tail -1 "$(deep_agent)/started" | grep -q "/second\""; then
      why="the run was not in the second project's folder"
    fi
  fi
  [ -n "$why" ] || why=$(deep_unsaved "$mark")
  deep_projects "$file" "$(deep_project Sample "$dir/project")"
  echo "$why"
}

# Spec 507-check-it, in the same start as the real Esc. Each prints why it failed (deep_live_verdict).
#
# AC-12a: Add folder… opens macOS's own panel; a folder's path typed there with real keys ("/" asks for a
# path), and ↵ twice, bring that folder to the page and the config. The panel opened: the letters would
# otherwise be the fixture's or the page's, and no folder came.
deep_folder_panel() {
  local why folder="$HOME/hyperme-live-recipes"
  mkdir -p "$folder"
  deep_page_begin
  why=$(deep_page)
  if [ -z "$why" ] && ! until_n 10 deep_press "Add folder…"; then why="no Add folder… on the page: $(deep_page_text)"; fi
  if [ -z "$why" ]; then
    sleep 3
    rw list > "$ask_keys/deep_folder_panel/windows.tsv" 2> /dev/null
    if ! "$gesture" type / hid || ! sleep 2 || ! "$gesture" type "${folder#/}" hid; then why="the gesture helper typed nothing"; fi
    sleep 2
    "$gesture" key return hid
    sleep 2
    "$gesture" key return hid
    until_n 10 deep_says "hyperme-live-recipes" || why="${why:-the folder chosen in the panel is not on the page: $(deep_page_text)}"
  fi
  if [ -z "$why" ] && ! grep -q '/hyperme-live-recipes"' "$(deep_config)"; then why="the folder is not in the config"; fi
  # A panel left open would hold the next check's keys.
  if [ -n "$why" ]; then "$gesture" key escape hid; "$gesture" key escape hid; fi
  deep_page_end
  rmdir "$folder"
  echo "$why"
}

# AC-17a: dictations made while Claude Code is checked are whole, and their key-down is measured
# (deep_dictation_verdict). One counts only when the check runs as its recording begins.
DEEP_DICTATIONS=5
deep_is() { invoke deep-is deep_tasks_view '{}'; [ "$(answer deep-is | jq -r '.ok.claude.is // empty')" = "$1" ]; }
dictation_during_a_check() {
  local why="" n was tool since
  tool=$(hm_quality_tool) || why="not measured: no hyperme-quality build"
  since=$(now_ms)
  for n in $(seq 1 "$DEEP_DICTATIONS"); do
    [ -z "$why" ] || break
    deep_updated
    was=$(newest_done)
    invoke check deep_tasks_check '{}'
    if ! until_n 10 deep_works -1; then why="dictation $n: no program of the check runs"; break; fi
    if ! press || ! until_fast 30 dictating; then why="dictation $n: the press started no recording"; break; fi
    deep_is checking || why="dictation $n: not measured: the check was over before it"
    until_n 60 newer_done "${was:-0}" || why="${why:-dictation $n: it is not whole}"
    if [ -z "$why" ] && [ "$(sql "SELECT text FROM dictations WHERE id = $(newest_done)")" != "$cleaned" ]; then why="dictation $n: its words are not the ones said"; fi
    until_n 60 deep_is passed || why="${why:-dictation $n: the check beside it did not pass}"
  done
  [ -n "$why" ] || "$tool" budgets --db "$data_dir/history/history.sqlite3" --since-ms "$since" --each key_down > "$ask_keys/dictation_during_a_check/key.txt" 2>&1
  echo "$why"
}
# deep_live_verdict <folder>: as real_esc_verdict, without the keys.
deep_live_verdict() {
  if ! [ -e "$1/ran" ]; then echo "the check did not run: $(cat "$(dirname "$1")/why.txt" 2> /dev/null)"; return 1; fi
  if grep -q . "$1/why.txt"; then cat "$1/why.txt"; return 1; fi
}
# deep_dictation_verdict <folder>: and from key-down to recording the middle one of the five is within 50 ms.
deep_dictation_verdict() {
  local rows median
  deep_live_verdict "$1" || return 1
  rows=$(grep -cE '^[0-9]+(\.[0-9]+)?$' "$1/key.txt" 2> /dev/null || true)
  if [ "${rows:-0}" -lt "$DEEP_DICTATIONS" ]; then echo "not measured: $rows key-downs of $DEEP_DICTATIONS"; return 1; fi
  median=$(grep -E '^[0-9]+(\.[0-9]+)?$' "$1/key.txt" | sort -n | awk '{ at[NR] = $1 } END { print at[int((NR + 1) / 2)] }')
  if awk -v m="$median" 'BEGIN { exit !(m > 50) }'; then echo "key-down to recording during a check: $median ms, over 50"; return 1; fi
  echo "key-down to recording during a check: $median ms"
}

# panel_shortcut_held_verdict <ask-box folder>: #1493: a real ⌥Space over the fixture opens the panel
# and a second one closes it, with a caret in its field (held-caret) and with text selected there
# (held-selection) or the caret in its password field (held-secure), and closes one a click on Hyper
# opened, with the fixture key (held-click). In held-repeat the first press is held for 1.2 s, and
# opens it once (AC-8). ⇧⌥Space reaches the fixture and opens nothing (held-caret). Each time the panel
# closed once in all, so no press acted twice (panel-log.json); the ask box's text is as in the panel a
# click opened before the first press (held-base); and
# the field's text and selection (of the password field, its length) are what they were and the
# fixture received no space bar; then a plain space reaches it. Says each fault with its folder.
panel_shortcut_held_verdict() {
  local way d s n bad=0 unread=0 was
  if ! [ -r "$1/held-base/opened.jsonl" ]; then echo "not measured: no panel opened by a click before the first ⌥Space"; return 3; fi
  for way in held-caret held-selection held-click held-repeat held-secure; do
    d="$1/$way"
    if ! [ -r "$d/opened.jsonl" ]; then
      echo "$way: not measured: no panel opened (no reader, no Hyper to click, or the shortcut did not open it)"
      unread=1
      continue
    fi
    was=$(state_of "$d/before.state" sel)
    case "$way,$was,$(state_of "$d/before.state" responder),$(state_of "$d/before.state" secure),$(state_of "$d/before.state" secureinput)" in
      held-caret,3,0,text,* | held-selection,0,2,text,* | held-click,3,0,text,* | held-repeat,3,0,text,* | held-secure,*,secure,3,1) ;;
      *) echo "$way: not measured: the field was not ready before: $(cat "$d/before.state" 2> /dev/null)"; unread=1; continue ;;
    esac
    if [ "$(cat "$d/gone" 2> /dev/null)" != yes ]; then echo "$way: a second ⌥Space left the panel on screen"; bad=1; fi
    n=$(jq '[.[] | select(.what == "closed")] | length' "$d/panel-log.json" 2> /dev/null)
    if [ "$n" != 1 ]; then echo "$way: the panel closed ${n:-an unread number of} times, not once"; bad=1; fi
    if ! in_front "$d/after.state"; then echo "$way: after it the fixture is not key: $(cat "$d/after.state" 2> /dev/null)"; bad=1; fi
    if [ "$way" = held-secure ]; then
      s=$(state_of "$d/after.state" secure)
      if [ "$s" != 3 ]; then echo "$way: the password field holds '$s' characters, not 3"; bad=1; fi
      if [ "$(state_of "$d/after.state" responder)" != secure ]; then echo "$way: the cursor is no longer in the password field"; bad=1; fi
    else
      for s in before after; do
        if [ "$(cat "$d/value-$s.txt" 2> /dev/null)" != aaa ]; then echo "$way: the field's text $s is '$(cat "$d/value-$s.txt" 2> /dev/null)', not aaa"; bad=1; fi
      done
      if [ "$(state_of "$d/after.state" sel)" != "$was" ]; then echo "$way: the field's selection is $(state_of "$d/after.state" sel), was $was"; bad=1; fi
    fi
    if ! [ -r "$d/keys.txt" ]; then
      echo "$way: no log of the fixture's keys (keys.txt)"
      bad=1
    elif got_key "$d/keys.txt" 49; then
      echo "$way: the space bar of ⌥Space reached the fixture"
      bad=1
    fi
    if ! got_key "$d/plain.txt" 49; then echo "$way: a plain space did not reach the fixture"; bad=1; fi
    if [ "$way" = held-caret ]; then
      if ! got_key "$d/shift.txt" 49; then echo "$way: ⇧⌥Space did not reach the fixture"; bad=1; fi
      if [ "$(cat "$d/shift-panel" 2> /dev/null)" != no ]; then echo "$way: ⇧⌥Space opened the panel"; bad=1; fi
    fi
    if [ "$(box_value "$d/opened.jsonl")" != "$(box_value "$1/held-base/opened.jsonl")" ]; then
      echo "$way: the ask box's text is '$(box_value "$d/opened.jsonl")', was '$(box_value "$1/held-base/opened.jsonl")'"
      bad=1
    fi
  done
  [ "$bad" = 0 ] || return 1
  [ "$unread" = 0 ] || return 3
}

# panel_click_outside_verdict <folder>: 5.5: a real click at the start of the fixture's field
# closes the panel, and the fixture is key with its caret there. Says each fault.
panel_click_outside_verdict() {
  local d=$1 bad=0
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  if [ "$(cat "$d/gone" 2> /dev/null)" != yes ]; then echo "a click in the fixture's field left the panel on screen"; bad=1; fi
  if ! in_front "$d/after.state"; then echo "after the click the fixture is not key: $(cat "$d/after.state" 2> /dev/null)"; bad=1; fi
  if [ "$(state_of "$d/after.state" sel)" != 0,0 ]; then echo "the click did not reach the fixture's field (caret at $(state_of "$d/after.state" sel), not 0,0)"; bad=1; fi
  [ "$bad" = 0 ] || return 1
  # With an empty field the caret is at its start whether or not the click landed.
  if ! [ "$(state_of "$d/after.state" text)" -ge 1 ] 2> /dev/null; then echo "not measured: the fixture's field was empty"; return 3; fi
}

# panel_outside_ways_verdict <folder>: #1256: what panel_click_outside_verdict asks, after each other
# way of opening the panel, a folder each: ⌥Space (shortcut), Hyper dragged with the panel open
# (drag), ⌥Space with Hyper hidden (hidden), over a Draft (draft), and over that Draft again once
# it came back (returned). The Draft is back, no longer parked, each time. Says each fault with its
# way; not measured when none is red and a way was not run.
panel_outside_ways_verdict() {
  local way said got bad=0 unread=0
  for way in shortcut drag hidden draft returned; do
    got=0
    if [ -e "$1/$way/dragged-shut" ]; then echo "$way: the drag of Hyper closed the panel"; bad=1; continue; fi
    said=$(panel_click_outside_verdict "$1/$way") || got=$?
    if [ -n "$said" ]; then echo "$way: ${said//$'\n'/; }"; fi
    case "$got" in
      0)
        case "$way" in draft | returned)
          if [ "$(cat "$1/$way/back" 2> /dev/null)" != yes ]; then echo "$way: the Draft did not come back when the panel closed"; bad=1; fi ;;
        esac ;;
      3) unread=1 ;;
      *) bad=1 ;;
    esac
  done
  [ "$bad" = 0 ] || return 1
  [ "$unread" = 0 ] || return 3
}

# draft_follows_verdict <folder>: #1251: Hyper is dragged DRAFT_FAR_PT to the left, the panel opened
# there, Hyper sent home by Reset position and Draft picked at once. Each round <n> has
# <n>-panel.jsonl (the panel before), <n>-log.json (Rust's notes since) and <n>-hyper.txt (Hyper's
# centre at rest, "x y"). A round counts when the Draft's first card opened after Hyper was sent and
# before the panel was placed again, and the panel's old middle is more than 2 points from Hyper's
# new one. In each of those the card's middle is within 2 points of Hyper's. Not measured when no
# round counts. Says each fault.
DRAFT_ROUNDS=3
# shellcheck disable=SC2034 # read by rig-live.sh
DRAFT_FAR_PT=300
draft_follows_verdict() {
  local d=$1 n x old got counted=0 bad=0
  for ((n = 1; n <= DRAFT_ROUNDS; n++)); do
    x=$(cut -d ' ' -f 1 "$d/$n-hyper.txt" 2> /dev/null)
    old=$(panel_window_frame "$d/$n-panel.jsonl" | awk '{ print $1 + $3 / 2 }')
    got=$(jq -r '[.[].what] as $w | ($w | index("hyper_moved")) as $m | ($w | index("draft")) as $c | ($w | index("place")) as $p
      | if $m != null and $c != null and $m < $c and ($p == null or $p > $c) then .[$c] | .x + .w / 2 else empty end' "$d/$n-log.json" 2> /dev/null)
    if ! is_count "$x" || [ -z "$old" ] || [ -z "$got" ] || near "$old" "$x"; then continue; fi
    counted=$((counted + 1))
    if ! near "$got" "$x"; then echo "round $n: the Draft opened with its middle at $got, not at Hyper's $x"; bad=1; fi
  done
  [ "$bad" = 0 ] || return 1
  [ "$counted" -gt 0 ] || { echo "not measured: in no round did the Draft open between Hyper's move and the panel's"; return 3; }
  echo "$counted of $DRAFT_ROUNDS rounds counted"
}
near() { awk -v a="$1" -v b="$2" 'BEGIN { d = a - b; exit !(d <= 2 && d >= -2) }'; }

# panel_again_verdict <folder>: #1271: rounds.txt has one line a round, `<round> window=<yes|no>
# rust=<true|false> hyper=<true|false>`, read once a real Esc and a real click on Hyper at about the
# same moment, in either order, are over: whether the panel's window is on screen, whether Rust
# holds the panel for open, and what Rust last told Hyper. The three agree in each of the
# PANEL_AGAIN_ROUNDS rounds. Not measured when fewer than two rounds ended open: then hardly an opening came right after a close. After the
# last, ⌥Space opens the panel with the cursor in the box (box.jsonl), a click on Hyper closes it,
# and a real letter lands in the fixture's field. Says each fault.
PANEL_AGAIN_ROUNDS=8
panel_again_verdict() {
  local d=$1 bad=0 n line before after
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  for ((n = 1; n <= PANEL_AGAIN_ROUNDS; n++)); do
    line=$(grep "^$n " "$d/rounds.txt" 2> /dev/null)
    case "$line" in
      "$n window=yes rust=true hyper=true" | "$n window=no rust=false hyper=false") ;;
      "") echo "round $n was not read"; bad=1 ;;
      *) echo "after Esc and a click on Hyper at once the panel's window, Rust and Hyper do not agree: $line"; bad=1 ;;
    esac
  done
  if ! box_has_cursor "$d/box.jsonl"; then echo "⌥Space at the end did not open the panel with the cursor in the box"; bad=1; fi
  if [ "$(cat "$d/gone" 2> /dev/null)" != yes ]; then echo "the panel did not close at the end"; bad=1; fi
  if ! in_front "$d/after.state"; then echo "at the end the fixture is not key: $(cat "$d/after.state" 2> /dev/null)"; bad=1; fi
  before=$(state_of "$d/before.state" text)
  after=$(state_of "$d/after.state" text)
  if ! [ "${before:-x}" -ge 0 ] 2> /dev/null || [ "${after:-}" != $((before + 1)) ]; then
    echo "a letter typed at the end did not land in the fixture's field (its text ${before:-unread}, then ${after:-unread})"
    bad=1
  fi
  [ "$bad" = 0 ] || return 1
  n=$(grep -c ' window=yes ' "$d/rounds.txt")
  [ "$n" -ge 2 ] || { echo "not measured: the panel opened again in only $n of the $PANEL_AGAIN_ROUNDS rounds"; return 3; }
}

# panel_dictation_pastes_verdict <folder> <text>: issue 561, AC-9: with the panel opened over the
# fixture by a real click (so not key), a dictation for the app is pasted into the fixture's
# emptied field, not only copied: the field holds exactly <text> and the trace says `pasted`. The
# panel must still show after the dictation, or the step proves nothing. <folder> holds
# opened.jsonl, after.jsonl, value.txt and outcome.txt. Says each fault.
panel_dictation_pastes_verdict() {
  local d=$1 bad=0 got
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  if ! [ -s "$d/after.jsonl" ]; then echo "the panel was gone after the dictation, so its words were not pasted with it open"; bad=1; fi
  got=$(cat "$d/value.txt" 2> /dev/null) || { echo "the fixture's field could not be read after the dictation"; return 1; }
  if [ "$got" != "$2" ]; then echo "the fixture's field holds '${got}', not the dictated '$2'"; bad=1; fi
  got=$(cat "$d/outcome.txt" 2> /dev/null)
  if [ "$got" != pasted ]; then echo "the dictation ended '${got}', not pasted"; bad=1; fi
  return "$bad"
}

# panel_busy_paste_verdict <folder> <text>: #1266 AC-6: panel_dictation_pastes_verdict, with the
# app's main thread held across the paste: key-state.json (`GET /rig/key-state`) must say it was, or
# the step proves nothing. Says each fault.
panel_busy_paste_verdict() {
  local bad=0
  panel_dictation_pastes_verdict "$1" "$2" || bad=$?
  if [ "$bad" -ne 3 ] && ! jq -e '.held_main == true' "$1/key-state.json" > /dev/null 2>&1; then
    echo "the main thread was not held across the paste: $(head -c 200 "$1/key-state.json" 2> /dev/null)"
    bad=1
  fi
  return "$bad"
}

# busy_app_paste_verdict <folder> <text>: #1390 AC-1, AC-2: the fixture holds the ⌘V 1.2 s before its
# field reads the clipboard, as a busy app does. The field still gets exactly <text>, nothing
# changed the clipboard meanwhile, and afterwards it holds what it held before. <folder> holds
# held.txt (the fixture's `slow-paste` line), value.txt, outcome.txt, clip-before.txt and
# clip-after.txt. Not measured (3) when the fixture held no ⌘V. Says each fault.
busy_app_paste_verdict() {
  local d=$1 bad=0 got sent read
  sent=$(sed -n 's/^slow-paste sent=\([0-9]*\) read=[0-9]*$/\1/p' "$d/held.txt" 2> /dev/null)
  read=$(sed -n 's/^slow-paste sent=[0-9]* read=\([0-9]*\)$/\1/p' "$d/held.txt" 2> /dev/null)
  if [ -z "$sent" ] || [ -z "$read" ]; then echo "not measured: the fixture held no ⌘V"; return 3; fi
  if [ "$sent" != "$read" ]; then echo "the clipboard changed while the app was busy with the paste ($sent, then $read)"; bad=1; fi
  got=$(cat "$d/value.txt" 2> /dev/null) || { echo "the fixture's field could not be read after the dictation"; return 1; }
  if [ "$got" != "$2" ]; then echo "the fixture's field holds '${got}', not the dictated '$2'"; bad=1; fi
  got=$(cat "$d/outcome.txt" 2> /dev/null)
  if [ "$got" != pasted ]; then echo "the dictation ended '${got}', not pasted"; bad=1; fi
  got=$(cat "$d/clip-before.txt" 2> /dev/null)
  if [ -z "$got" ]; then echo "the clipboard could not be read before the dictation"; bad=1; fi
  if [ "$(cat "$d/clip-after.txt" 2> /dev/null)" != "$got" ]; then echo "the clipboard did not come back"; bad=1; fi
  return "$bad"
}

# copy_kept_verdict <folder>: #1390 AC-3: what the user copies while a dictation is on the clipboard is
# still there after the time the old contents would come back. <folder> holds copied.txt (what was
# copied, absent when no dictation was seen on the clipboard: not measured, 3) and clip-after.txt.
copy_kept_verdict() {
  local d=$1 got
  got=$(cat "$d/copied.txt" 2> /dev/null)
  [ -n "$got" ] || { echo "not measured: no dictation on the clipboard to copy after"; return 3; }
  if [ "$(cat "$d/clip-after.txt" 2> /dev/null)" != "$got" ]; then echo "what was copied after the dictation is gone from the clipboard"; return 1; fi
}

# quit_restores_clipboard_verdict <folder>: #1390 AC-6: the app asked to quit while a dictation is still
# on the clipboard ends by itself, with status 0, and the clipboard holds what it held before.
# <folder> holds clip-before.txt, clip-after.txt, code.txt (the app's exit status, empty when it
# did not end) and took.txt (ms from the dictation on the clipboard to the app gone). Not measured
# (3) when no dictation was on the clipboard, or when the app took 1.5 s or more: the paste's own
# timer (2 s) could then have put it back. Says each fault.
quit_restores_clipboard_verdict() {
  local d=$1 bad=0 got took
  took=$(cat "$d/took.txt" 2> /dev/null)
  [ -n "$took" ] || { echo "not measured: no dictation on the clipboard to quit during"; return 3; }
  got=$(cat "$d/code.txt" 2> /dev/null)
  if [ "$got" != 0 ]; then echo "the app did not quit by itself (status '${got:-still running}')"; return 1; fi
  got=$(cat "$d/clip-before.txt" 2> /dev/null)
  if [ -z "$got" ]; then echo "the clipboard could not be read before the dictation"; bad=1; fi
  if [ "$(cat "$d/clip-after.txt" 2> /dev/null)" != "$got" ]; then echo "the clipboard did not come back when the app quit"; bad=1; fi
  if [ "$bad" -eq 0 ] && [ "$took" -ge 1500 ]; then echo "not measured: the app took $took ms to quit, so the paste's own timer may have run"; return 3; fi
  return "$bad"
}

# ending_pastes_nothing_verdict <folder> <text>: #1498 AC-4: the app asked to quit while a dictation
# is still being written, its end held for some seconds, pastes and copies nothing: the fixture's
# field stays empty, <text> is never on the clipboard, which holds what it held before, and the
# next start has the dictation as failed, with its sound to retry (AC-3). <folder> holds clip-before.txt,
# at-quit.txt and clip-after.txt (the clipboard), outcome.txt (the dictation's trace), code.txt (the
# app's exit status, empty when it did not end), seen (only when <text> was on the clipboard),
# value.txt and state.txt (its row after the next start). Not measured (3) when the words came
# before the quit, or the dictation never got as far as the paste. Says each fault.
ending_pastes_nothing_verdict() {
  local d=$1 bad=0 got before
  got=$(cat "$d/at-quit.txt" 2> /dev/null)
  if [ -z "$got" ] || [ "$got" = "$2" ]; then echo "not measured: no quit before the dictation was written"; return 3; fi
  got=$(cat "$d/code.txt" 2> /dev/null)
  if [ "$got" != 0 ]; then echo "the app did not quit by itself (status '${got:-still running}')"; return 1; fi
  got=$(cat "$d/outcome.txt" 2> /dev/null)
  case $got in
    "failed paste") ;;
    pasted* | copied*) echo "the dictation ended '${got% }' while the app was ending"; bad=1 ;;
    *) echo "not measured: the dictation never got as far as the paste ('$got')"; return 3 ;;
  esac
  if [ -e "$d/seen" ]; then echo "the dictated words were on the clipboard while the app was ending"; bad=1; fi
  got=$(cat "$d/value.txt" 2> /dev/null) || { echo "the fixture's field could not be read"; return 1; }
  if [ -n "$got" ]; then echo "the fixture's field holds '$got'"; bad=1; fi
  before=$(cat "$d/clip-before.txt" 2> /dev/null)
  if [ -z "$before" ]; then echo "the clipboard could not be read before the dictation"; bad=1; fi
  if [ "$(cat "$d/clip-after.txt" 2> /dev/null)" != "$before" ]; then echo "the clipboard is not what the user had"; bad=1; fi
  got=$(cat "$d/state.txt" 2> /dev/null)
  if [ "$got" != "failed with sound" ]; then echo "after the next start the dictation is '$got' in History, not failed with its sound to retry"; bad=1; fi
  return "$bad"
}

# panel_key_holds_paste_verdict <folder> <paste folder>: issue 561: with the rig saying the native
# panel is key (`/rig/panels-key/native`), a dictation for the app is only copied: the fixture's
# emptied field stays empty and the trace says `copied`. <folder> holds override and dictated
# (`yes` each), value.txt and outcome.txt. Not measured (3) unless the paste/ step before it ended
# `pasted` (<paste folder>/outcome.txt): in a run where nothing pastes, an empty field proves
# nothing. Says each fault.
panel_key_holds_paste_verdict() {
  local d=$1 bad=0 got
  [ "$(cat "$2/outcome.txt" 2> /dev/null)" = pasted ] || { echo "not measured: the paste step before it did not paste ('$(cat "$2/outcome.txt" 2> /dev/null)'), so an empty field proves nothing"; return 3; }
  [ "$(cat "$d/override" 2> /dev/null)" = yes ] || { echo "the rig took no panels-key override"; return 1; }
  [ "$(cat "$d/dictated" 2> /dev/null)" = yes ] || { echo "no done dictation after the press with a key panel"; return 1; }
  got=$(cat "$d/value.txt" 2> /dev/null) || { echo "the fixture's field could not be read after the dictation"; return 1; }
  if [ -n "$got" ]; then echo "with a key panel the words were pasted: the fixture's field holds '${got}'"; bad=1; fi
  got=$(cat "$d/outcome.txt" 2> /dev/null)
  if [ "$got" != copied ]; then echo "the dictation ended '${got}', not copied"; bad=1; fi
  return "$bad"
}

# The window a click at <x> <y> lands on, from a window list (`rig-windows list`: number, pid,
# owner, layer, on screen, x, y, w, h, title, front to back): the first window on screen that
# holds the point, as "<owner> (<pid>) layer <layer> '<title>'". The Dock's own full-screen window
# (layer 20, over every app) takes a click only on its tiles, and the pointer's takes none: both
# are passed over. A list cannot tell a window that lets clicks through: HyperMe's empty pill
# (layer 25, 120x32) is named for a click that reaches the panel under it. Prints "none" when no window holds
# it, and "unknown" when the point is not two numbers (Hyper's centre can be a half point) or a
# window that came or went as the list was read (`?`) holds it. A click on the wallpaper lands on the Dock's or Finder's desktop windows (red live nights of
# 21 December 2026: something clicked the wallpaper and macOS revealed the desktop).
window_at() {
  case "$2:$3" in *[!0-9.:-]* | :* | *:) echo unknown; return ;; esac
  [ -r "$1" ] || { echo none; return; }
  awk -F'\t' -v x="$2" -v y="$3" '$5 ~ /^[1?]$/ && !($3 == "Dock" && $4 == 20) && !($3 == "Window Server" && $10 == "Cursor") && x >= $6 && x < $6 + $8 && y >= $7 && y < $7 + $9 {
    if ($5 == "?") { untold = 1; exit }
    if (!found++) top = sprintf("%s (%s) layer %s '"'"'%s'"'"'", $3, $2, $4, $10)
  } END { print untold ? "unknown" : found ? top : "none" }' "$1" 2> /dev/null || echo none
}

# keep_missing_panel <app start> <name>: after a click on Hyper that opened no panel (#1221), what
# was on screen, in look/, which the workflow keeps on both tries: the window lists at the click
# and now, the screen, the app in front, the pill's page, and what that start of the app printed
# and logged. Evidence only: it judges nothing.
keep_missing_panel() {
  local to="$work/look/no-panel-$2"
  mkdir -p "$to"
  # click_hyper makes no click when Hyper is not at rest: the last list is then an older gesture's.
  if [ "${last_gesture:-}" = "click ${hyper_at:-}" ]; then
    cp "$work/gesture-before.tsv" "$to/windows-at-click.tsv" 2> /dev/null
  fi
  rw list > "$to/windows.tsv" 2> /dev/null
  screencapture -x -o "$to/screen.png" 2> /dev/null
  {
    echo "front: $(front_app)"
    rw pointer 2> /dev/null
    echo "pill's page: $(js pill "return document.body.outerHTML.slice(0, 4000)" 2> /dev/null)"
  } > "$to/state.txt"
  cp "$work/app-$1.out" "$to/app.txt" 2> /dev/null
  cat "$work/$1/logs/"*.log > "$to/logs.txt" 2> /dev/null
  return 0
}

# keep_after_click <name>: after a click on Hyper opened no panel and the next click, on the fixture,
# was made (#1221): did Hyper go with the pointer, as a press ended late would take it? Beside that
# panel's evidence, the window list as that click ended (the pointer is in it, as the Window Server's
# window "Cursor") and one now, about 3.5 s later, Hyper's centre in each, the pointer, its button and
# the app in front. `front` may make no click: the last list is then the one of the click on Hyper, so
# it is not kept, and the last gesture is named.
# Nothing for a panel that opened. Evidence only: it judges nothing.
keep_after_click() {
  local to="$work/look/no-panel-$1" list
  [ -d "$to" ] || return 0
  if [ "${last_gesture:-}" = "click $(field_centre)" ]; then
    cp "$work/gesture-after.tsv" "$to/windows-click-ended.tsv" 2> /dev/null
  fi
  rw list > "$to/windows-after-click.tsv" 2> /dev/null
  {
    echo "last gesture: ${last_gesture:-unknown}"
    rw pointer 2> /dev/null
    echo "front: $(front_app)"
    for list in windows-at-click windows windows-click-ended windows-after-click; do
      [ -s "$to/$list.tsv" ] || { echo "Hyper in $list: no list"; continue; }
      echo "Hyper in $list: $(bubble_centre "$to/$list.tsv" "$pid" 2> /dev/null || echo none)"
    done
  } > "$to/after-click.txt"
  return 0
}

# windows_in_order <window list>: its windows on screen are front to back, as far as their layers
# tell: none after one of a lower layer (#1244). False with no list.
windows_in_order() {
  [ -r "$1" ] && awk -F'\t' '$5 == 1 { if (seen && $4 > last) bad = 1; seen = 1; last = $4 } END { exit bad || !seen }' "$1"
}

# flick_on_home <window list> <pid> <x> <y>: that app's Home (its layer 0 window) is the window at
# the point; false too with no list.
flick_on_home() {
  case "$(window_at "$1" "$3" "$4")" in *" ($2) layer 0 "*) return 0 ;; esac
  return 1
}

# calendar_flick_points <start> <hours>: run 2f's calendar flick, later (60) when the window has
# three hours of the day after it, else earlier (-60): from 17:00 it ends at 24:00 (#1191).
calendar_flick_points() {
  if [ $((${1:-0} + ${2:-10} + 3)) -le 24 ]; then echo 60; else echo -60; fi
}

# Whether macOS's "Click wallpaper to reveal desktop" window (WindowManager's one-time education
# window) is on screen in a window list: "up" or "down".
desktop_prompt() {
  if awk -F'\t' '$5 == 1 && index($3, "WindowManagerShowDesktopEducati") == 1 { found = 1 } END { exit !found }' "$1" 2> /dev/null; then
    echo up
  else
    echo down
  fi
}

# The fixture's window frame in a window list, "<x>,<y> <w>x<h>", or "none".
fixture_frame() {
  [ -r "$1" ] || { echo none; return; }
  awk -F'\t' '$10 == "Rig live fixture" { printf "%s,%s %sx%s\n", $6, $7, $8, $9; found = 1; exit } END { if (!found) print "none" }' "$1" 2> /dev/null || echo none
}

# home_settled <list> <later list> <pid> <front pid> <x> <y>: Home has finished coming to the front:
# the app is the front app, and in both lists its normal window (layer 0) is the one a click at the
# fixture's field, <x> <y>, lands on. Until then a raise of the fixture does not hold: Home comes up
# over it (#1244, the red first try of the night of 22 December 2026).
home_settled() {
  local list
  [ -n "$3" ] && [ "$4" = "$3" ] || return 1
  for list in "$1" "$2"; do
    case "$(window_at "$list" "$5" "$6")" in *" ($3) layer 0 "*) ;; *) return 1 ;; esac
  done
}

# report_check <check> <verdict> [arguments...]: runs the verdict and reports the check from it.
# scripts/rig-live.sh reports every check through here, never with a bare `ok` (the verifier of PR
# 959: a verdict's wiring to its line had no offline test), and scripts/test-rig-live.sh holds both.
report_check() {
  local name=$1 why status=0
  shift
  if ! check_wanted "$name"; then
    # A click missed in a run that nobody reports is no fault of the next one.
    if [ -s "${missed_clicks:-}" ]; then : > "$missed_clicks.told"; fi
    return 0
  fi
  why=$("$@") || status=$?
  # Whatever the verdict read, green too: it may rest on a click that never was.
  if [ -s "${missed_clicks:-}" ]; then
    status=1
    why="a click was asked for and not made: $(tr '\n' ';' < "$missed_clicks") $why"
    : > "$missed_clicks.told"
  fi
  # #1221: a click that left the button down is named with every check of that start of the app
  # that is not green: a run clicks first and reports its checks after.
  if [ "$status" -ne 0 ] && [ -s "${stuck_clicks:-}" ]; then why="#1221, $(tr '\n' ';' < "$stuck_clicks") $why"; fi
  report_measured "$name" "$status" "$why"
  # scripts/rig-live.sh notes the screen after each check (where the desktop prompt and the
  # fixture are); the offline tests define no such hook.
  if declare -F live_after_check > /dev/null; then live_after_check "$name"; fi
}

# missed_click <why>: a click, double-click or drag that a check asked for and that was not made (a window
# over its spot, no point for it, or the gesture failed). Every check reported next is red with it, until the
# app's next start: a check once went on without its click and its verdict spoke of the app (runs
# 52054337583, 52064110191). In files, since some callers run in a subshell; not on stdout, which they keep.
missed_click() {
  if [ -n "${missed_clicks:-}" ]; then
    forget_told_clicks
    echo "$1" >> "$missed_clicks"
  fi
  echo "#   a click was asked for and not made: $1" | tee -a "$tap" >&2
}
# forget_told_clicks: the missed clicks that a check has already reported are gone; one not reported yet
# stays, over a start of the app too, since a run of several starts reports its checks at its end.
forget_told_clicks() {
  if [ -e "$missed_clicks.told" ]; then rm -f "$missed_clicks.told"; : > "$missed_clicks"; fi
}

# #1221: the left button, `up` or `down`, as the window server has it; empty when it cannot be read.
button_state() { rw pointer 2> /dev/null | sed -n 's/^.* left //p'; }
button_not_down() { [ "$(button_state)" != down ]; }
# name_stuck_click <file> <gesture>: a line in <file> when the button is still down 2 s after the
# gesture helper ended (it stays up to 2 s of its own for the button, Gesture.swift).
# The gesture is not sent again. The report says that, and a release that came late, whatever the
# checks say (not on stdout: some callers keep the gesture's output).
name_stuck_click() {
  local said
  button_not_down && return 0
  if until_n 2 button_not_down; then
    said="the left button was still down after a gesture, and up within 2 s: $2"
  else
    said="the left button was still down 2 s after: $2"
    echo "$said" >> "$1"
  fi
  echo "#   #1221: $said" >> "$tap"
}
# start_click_word <file>: how the click at a start ended, after name_stuck_click wrote <file>:
# `up`; `late`, let go by itself in the 3 s after those 2; `lost`, still down then; or `unread`.
start_click_word() {
  local state
  if [ ! -s "$1" ]; then
    state=$(button_state)
    echo "${state:-unread}"
  elif until_n 3 button_not_down; then
    echo late
  else
    echo lost
  fi
}
# start_click <x> <y> <stuck file> <word file>: one click on the fixture there, how it ended into
# <word file>, then the button let go, so the checks after it start clean. No word when nothing was
# clicked. A button that cannot be let go stays in <stuck file>.
start_click() {
  if ! until_n 3 fixture_under "$1" "$2"; then
    missed_click "in the app's start (#1221): the fixture is not under $1 $2"
    return
  fi
  say "#   #1221: the click in the app's start comes $(($(now_ms) - ${app_started_ms:-0})) ms after it"
  local status=0
  "$gesture" click "$1" "$2" || status=$?
  # Status 3: posted, and the press or the release not taken by the system in 2 s.
  [ "$status" -eq 0 ] || [ "$status" -eq 3 ] || return
  start_click_word "$3" > "$4"
  if [ "$status" -eq 3 ] && [ "$(cat "$4")" != lost ]; then echo untaken > "$4"; fi
  for _ in 1 2 3; do
    button_not_down && break
    "$gesture_bin" click "$1" "$2"
  done
  if button_not_down; then : > "$3"; else say "#   #1221: the button is still down after three more clicks"; fi
}
# start_click_verdict <file with start_click_word's word>: how one click on the fixture's field
# about 2 s after a start ended (#1221). While the gesture helper ended 60 ms after the release, the
# button stayed down in 1 start of 7 to 1 of 40, by the run; now that it stays (Gesture.swift,
# stayFor), none should.
start_click_verdict() {
  case "$(cat "$1" 2> /dev/null)" in
    up) echo "#1221: 1 click in the app's start, 0 stuck" ;;
    late) echo "#1221: 1 click in the app's start, 1 stuck: the button was still down 2 s after the helper ended, then went up by itself"; return 1 ;;
    lost) echo "#1221: 1 click in the app's start, 1 stuck: the button was still down 5 s after the helper ended"; return 1 ;;
    untaken) echo "#1221: 1 click in the app's start, its press or release not taken by the system in 2 s"; return 1 ;;
    *) echo "#1221: not measured: no click in the app's start, or the button could not be read"; return 3 ;;
  esac
}

# #1233 AC-3, spec 1364 AC-4: <readings>, one line a capture of the window that draws the dictation
# while it nears its limit: milliseconds, the window's width and height, the words read in it. By
# <look> (dictation_look) that is Hyper's own, square, or the black pill's, 120 by 32, which is only
# there while it records: a moment without it is a line with `-` for its size, and ends the count.
# It counts down: at least
# four different seconds of the last ten are read, each later one smaller, in a window of one size.
# The recogniser may miss a capture, so not every second is asked for. No second stays for 3 s, and
# the last two captures have none: the countdown does not outlive the dictation. No capture at all
# is not measured.
bubble_countdown_verdict() { # <readings> <look>
  case "${2:-}" in black | glass) ;; *) echo "not measured: the app did not say its dictation look"; return 3 ;; esac
  awk -F'\t' '$2 != "-" { found = 1 } END { exit !found }' "$1" 2> /dev/null \
    || { echo "the window with the dictation was never captured"; return 3; }
  awk -F'\t' -v look="$2" '
    $2 != "-" {
      size[$2 "x" $3] = 1
      if (look == "black" ? $2 "x" $3 != "120x32" : $2 != $3) wrong = $2 "x" $3
    }
    match($4, /0:(10|0[1-9])/) {
      left = substr($4, RSTART + 2, 2) + 0
      if (seen && left > last) { print "the countdown went up, from " last " to " left; bad = 1 }
      if (!seen || left != last) { seen++; since = $1 }
      if ($1 - since > 3000 && !stuck++) { print "0:" left " stayed for more than 3 s"; bad = 1 }
      last = left
      at = NR
    }
    END {
      for (s in size) sizes++
      if (sizes != 1) { print "the window changed size"; bad = 1 }
      if (wrong != "") { print "a window of " wrong " is not the " look " look\047s"; bad = 1 }
      if (seen && NR - at < 2) { print "the countdown is still there at the last capture"; bad = 1 }
      if (seen < 4) { print "only " seen + 0 " of the last ten seconds read in the pill"; bad = 1 }
      exit bad
    }' "$1"
}

# --- Spec 1364: the black dictation pill (run 2i) -------------------------------------------------
# Each step keeps a folder: window lists (*.tsv, from `rig-windows list`), the fixture's states
# (*.state) and what else its verdict reads. rig-live.sh reports each check as
# `black_pill_verdict <step> <look> <pid> <folder> …`.

# dictation_look <the app's output>: `black` or `glass`, as the app says once at start.
dictation_look() { sed -nE 's/^HyperMe: dictation look: (black|glass)$/\1/p' "$1" 2> /dev/null | head -1; }
# dictation_window <windows> <pid>: the black pill's window on screen, by its name.
dictation_window() {
  local found
  found=$(awk -F'\t' -v pid="$2" '$2 == pid && $5 == 1 && $10 == "Dictation pill" { print $1 }' "$1" 2> /dev/null)
  [ -n "$found" ] && [ "$(echo "$found" | grep -c .)" -eq 1 ] || return 1
  echo "$found"
}
# pill_gone <windows> <pid>: a list was read and has no pill on screen, nor one that came or went as
# it was read (`?`): not finding the pill's window is not enough to write that it is gone.
pill_gone() { [ -s "$1" ] && ! awk -F'\t' -v pid="$2" '$2 == pid && $5 ~ /^[1?]$/ && $10 == "Dictation pill" { found = 1 } END { exit !found }' "$1"; }
# frame_of <windows> <pid> <name>: that window's "x y w h" on screen; fails without it.
frame_of() { awk -F'\t' -v pid="$2" -v name="$3" '$2 == pid && $5 == 1 && $10 == name { print $6, $7, $8, $9; found = 1; exit } END { exit !found }' "$1" 2> /dev/null; }
# rows_beside_pill <windows> <pid>: Hyper's height, and the pill's top and bottom in it, in points.
rows_beside_pill() {
  local y h hyper
  hyper=$(awk -F'\t' -v pid="$2" '$2 == pid && $5 == 1 && $4 > 0 && $8 == $9 { print $7, $9; exit }' "$1" 2> /dev/null)
  read -r _ y _ h <<< "$(frame_of "$1" "$2" "Dictation pill")"
  [ -n "$hyper" ] && [ -n "${h:-}" ] && [ "$y" -ge "${hyper% *}" ] || return 1
  echo "${hyper#* } $((y - ${hyper% *})) $((y - ${hyper% *} + h))"
}
# pill_point <windows> <pid> cancel|finish|middle|outer: the point to click, "x y". ✕ and ✓ are 20 pt
# across, 8 pt from the ends of the 140 pt pill; their points, and `outer` of the held one, are in
# the part of the pill that lies outside Hyper's cell. Fails when the pill has no such point.
pill_point() {
  local x y w h hyper from
  read -r x y w h <<< "$(frame_of "$1" "$2" "Dictation pill")"
  hyper=$(bubble_centre "$1" "$2") || return 1
  case "$3:$w" in
    cancel:140) from=12 ;;
    finish:140) from=128 ;;
    outer:120) from=6 ;;
    middle:*) echo "$((x + w / 2)) $((y + h / 2))"; return ;;
    *) return 1 ;;
  esac
  awk -v at="$((x + from))" -v hyper="${hyper%% *}" 'BEGIN { d = at - hyper; exit !(d < -48 || d > 48) }' || return 1
  echo "$((x + from)) $((y + h / 2))"
}
# pill_across <windows> <pid> <width>: the one pill, that wide and 32 pt high, in front of Hyper and
# across his middle. Says each fault.
pill_across() {
  local x y w h hyper n
  n=$(awk -F'\t' -v pid="$2" '$2 == pid && $5 == 1 && $10 == "Dictation pill"' "$1" 2> /dev/null | grep -c .)
  if [ "$n" != 1 ]; then echo "$(basename "$1"): $n dictation pills on screen, not one"; return 1; fi
  if untold "$1" "$2" "Dictation pill"; then echo "$(basename "$1"): a dictation pill came or went as the list was read"; return 1; fi
  read -r x y w h <<< "$(frame_of "$1" "$2" "Dictation pill")"
  if [ "$w $h" != "$3 32" ]; then echo "$(basename "$1"): the pill is $w by $h, not $3 by 32"; return 1; fi
  hyper=$(bubble_centre "$1" "$2") || { echo "$(basename "$1"): no Hyper on screen"; return 1; }
  if ! near "$((y + 16))" "${hyper#* }"; then echo "$(basename "$1"): the pill is not across Hyper's middle"; return 1; fi
  if ! awk -F'\t' -v pid="$2" '$2 == pid && $5 == 1 && $10 == "Dictation pill" { pill = NR } $2 == pid && $5 == 1 && $8 == $9 && $4 > 0 { hyper = NR } END { exit !(pill < hyper) }' "$1"; then
    echo "$(basename "$1"): Hyper is in front of the pill"
    return 1
  fi
}
# no_pill <windows> <pid>: the pill is gone and Hyper is there.
no_pill() {
  if [ -n "$(frame_of "$1" "$2" "Dictation pill")" ]; then echo "$(basename "$1"): the pill is still on screen"; return 1; fi
  if untold "$1" "$2" "Dictation pill"; then echo "$(basename "$1"): the pill came or went as the list was read"; return 1; fi
  bubble_centre "$1" "$2" > /dev/null || { echo "$(basename "$1"): no Hyper on screen"; return 1; }
}
# no_press <folder>: the fixture's presses were kept, and there were none.
no_press() {
  [ -r "$1/presses.txt" ] || { echo "no log of the fixture's presses"; return 1; }
  if [ -s "$1/presses.txt" ]; then echo "a press came through to the fixture: $(tr '\n' ' ' < "$1/presses.txt")"; return 1; fi
}
# same_focus <folder> <state> <before>: the fixture in front, its selection as before.
same_focus() {
  if ! in_front "$1/$2.state"; then echo "the fixture lost the keyboard ($2): $(cat "$1/$2.state" 2> /dev/null)"; return 1; fi
  if [ -z "$(state_of "$1/$3.state" sel)" ] || [ "$(state_of "$1/$2.state" sel)" != "$(state_of "$1/$3.state" sel)" ]; then
    echo "the fixture's selection changed ($2): $(state_of "$1/$2.state" sel), was $(state_of "$1/$3.state" sel)"
    return 1
  fi
}

# black_pill_verdict <step> <look> <pid> <folder> …: the step's own verdict when the app says its
# look is black. With the glass one, that no list of the step, taken during a dictation, has the
# pill's window. Not measured without the app's line or without a list.
black_pill_verdict() {
  local step=$1 look=$2 pid=$3 d=$4 lists found
  shift 4
  lists=$(find "$d" -name '*.tsv' -size +0 2> /dev/null | grep -c .)
  [ "$lists" -gt 0 ] || { echo "not measured: no window list at '$d'"; return 3; }
  case "$look" in
    black) "pill_${step}_verdict" "$pid" "$d" "$@" ;;
    glass)
      found=$(find "$d" -name '*.tsv' -exec grep -l "Dictation pill" {} +)
      if [ -n "$found" ]; then echo "a dictation pill's window with the glass look: $found"; return 1; fi
      echo "the look is glass: no pill's window in $lists lists"
      ;;
    *) echo "not measured: the app did not say its dictation look"; return 3 ;;
  esac
}

# AC-2: held.tsv has the pill, 120 pt and in the middle of Hyper, and no words pill that before.tsv
# had not; after.tsv has Hyper alone. hyper-held.txt and hyper-after.txt count the colours of
# Hyper's own window: he is not drawn under the pill, and is again after it.
pill_held_verdict() {
  local pid=$1 d=$2 bad=0 x y w h hyper n
  if pill_across "$d/held.tsv" "$pid" 120; then
    read -r x y w h <<< "$(frame_of "$d/held.tsv" "$pid" "Dictation pill")"
    hyper=$(bubble_centre "$d/held.tsv" "$pid")
    if ! near "$((x + 60))" "${hyper%% *}"; then echo "the pill is at $x $y, not centred on Hyper at $hyper"; bad=1; fi
  else
    bad=1
  fi
  if [ "$(panel_windows "$d/held.tsv" "$pid" | grep -c .)" -gt "$(panel_windows "$d/before.tsv" "$pid" 2> /dev/null | grep -c '[0-9]')" ]; then
    echo "another window of HyperMe's came with the pill"
    bad=1
  fi
  no_pill "$d/after.tsv" "$pid" || bad=1
  for n in held after; do is_count "$(cat "$d/hyper-$n.txt" 2> /dev/null)" || { echo "not measured: Hyper's window was not captured ($n)"; [ "$bad" = 1 ] || return 3; return 1; }; done
  if [ "$(cat "$d/hyper-held.txt")" -gt 2 ]; then echo "Hyper is drawn under the pill"; bad=1; fi
  if [ "$(cat "$d/hyper-after.txt")" -le 2 ]; then echo "Hyper is not back after the pill"; bad=1; fi
  return "$bad"
}

# #1435: a rig build that holds the pill's two marks, which pill_cuts reads.
pill_marks_in() { # <binary>
  grep -aq 'pill turned back' "$1" && grep -aq 'pill window gone' "$1"
}

# #1435 AC-3: each of the three dictations that Escape ended, one line each: a word, then its times in ms.
# cuts.txt (`gesture cut`): when Fn went down, Escape was posted and Fn went up. marks.txt: the app's
# `recording`, written just before the bubble is told, so never after the opening began; "pill turned back",
# as `end()` begins; "pill window gone", once `go()` has taken the window off. frames.tsv (`rig-windows
# frames`, one after another): the samples that saw the pill. outcomes.txt: how each dictation was traced,
# the newest first. All on the uptime clock. The word is the first of these that fits:
#   ended   not traced as cancelled: a dictation that fails takes its pill away the same way
#   slow    the pill was still seen when Fn was let go, and turned back less than 360 ms before that, or
#           after: it may be on its way, which takes 180, twice that on a slow Mac
#   stays   it was still seen then and turned back earlier, or never: Escape did not take it away
#   never   it was not seen, and there is no mark, `recording` either: Escape came before all of them.
#           After `recording` the app shows the pill and ends it, so that one alone is `lost`
#   lost    a mark missing, twice there or out of order
#   unseen  it turned back before the pill was seen: nothing known to be on screen was cut
#   short   it turned back less than 163 ms after `recording`: opening takes 180, less one 60 Hz frame
#   late    it turned back later than that: it may have opened whole
# "clocks" alone, with why, when the times cannot be compared.
pill_cuts() { # <dir>
  local d=$1 name
  set --
  for name in cuts.txt marks.txt outcomes.txt frames.tsv; do if [ -r "$d/$name" ]; then set -- "$@" "$d/$name"; fi; done
  awk -F'\t' '
    FILENAME ~ /cuts.txt$/ {
      if (NF != 3) { broken = 1; next }
      if ($1 == "fn down") down[++cuts] = $2
      else if ($1 == "escape") { escape[cuts] = $2; n++ }
      else if ($1 == "fn up") { up[cuts] = $2; m++ }
      apart[++lines] = $3 - $2
      next
    }
    FILENAME ~ /marks.txt$/ { mark[++marks] = $1; at[marks] = $2 / 1e6; next }
    FILENAME ~ /outcomes.txt$/ { outcome[++outcomes] = $0; next }
    /^# clock / { split($0, a, " "); wall = a[3]; base = ""; next }
    /^# uptime / { split($0, a, " "); base = a[3]; if (wall != "") gap[++samplers] = wall - base; next }
    /^#/ || NF < 9 || $6 == "-" { next }
    { pill[++pills] = base + $1 }
    # The time of the mark in this dictation, from its Fn to the next; 0 unless it is there once.
    function one(name, i,   j, found, count) {
      for (j = 1; j <= marks; j++)
        if (mark[j] == name && at[j] >= down[i] && (i == cuts || at[j] < down[i + 1])) { found = at[j]; count++ }
      return count == 1 ? found : 0
    }
    END {
      said = ""
      if (broken || cuts != 3 || n != 3 || m != 3) said = "the times of the three presses are not all there"
      else if (samplers != 3) said = "the three samplers did not all say their clocks"
      else for (i = 1; i <= lines; i++) { off = apart[i] - gap[int((i + 2) / 3)]; if (off > 10 || off < -10) said = "the two clocks are " int(off) " ms apart" }
      if (said != "") { print "clocks " said; exit }
      for (i = 1; i <= cuts; i++) {
        first = last = 0
        for (j = 1; j <= pills; j++) {
          t = pill[j]
          if (t >= down[i] && (i == cuts || t < down[i + 1])) { if (!first) first = t; last = t }
        }
        r = one("recording", i); b = one("pill turned back", i); g = one("pill window gone", i)
        if (outcomes != 3 || outcome[4 - i] != "cancelled") word = "ended"
        else if (last && last >= up[i]) word = b > up[i] - 360 ? "slow" : "stays"
        else if (!first && !r && !b && !g) word = "never"
        else if (!r || !b || !g || b < r || b < escape[i] || g < b || g >= up[i]) word = "lost"
        else if (!first || first >= b) word = "unseen"
        else word = b - r < 163 ? "short" : "late"
        printf "%s cut %d, Escape %.0f after Fn:", word, i, escape[i] - down[i]
        if (b) printf " %.1f from Escape to the turn back,", b - escape[i]
        if (b && r) printf " %.1f from recording to it,", b - r
        if (b && g) printf " %.1f from it to the window off,", g - b
        if (first) printf " seen from %.1f to %.1f after Fn", first - down[i], last - down[i]
        else printf " never seen"
        print ""
      }
    }' "$@" < /dev/null 2> /dev/null
}

# #1435 AC-3, on pill_cuts' lines: at least one short and nothing wrong with the others is green. Red: one
# stays, or after one of the three the pill does not go (after-N.tsv) or Hyper is not drawn (hyper-after-N.txt
# counts his colours); red comes first, whatever else could not be read. Anything else is not measured. How
# soon the app acts on Escape is printed and judged by nobody: no document gives it a limit. That a change
# keeps its bars and goes on from what is on screen is the Swift tests' part.
pill_cut_short_verdict() {
  local pid=$1 d=$2 bad=0 unread="" cuts i n
  cuts=$(pill_cuts "$d")
  echo "$cuts"
  if grep -q '^stays ' <<< "$cuts"; then echo "a cancelled dictation's pill was still there when Fn was let go"; bad=1; fi
  for i in 1 2 3; do
    # No list at all says nothing of the pill.
    if [ -s "$d/after-$i.tsv" ]; then no_pill "$d/after-$i.tsv" "$pid" || bad=1; else unread="the windows after cut $i were not listed"; fi
    n=$(cat "$d/hyper-after-$i.txt" 2> /dev/null)
    if ! is_count "$n"; then unread="Hyper's window was not captured after cut $i"; elif [ "$n" -le 2 ]; then echo "Hyper is not back after cut $i"; bad=1; fi
  done
  [ "$bad" = 0 ] || return 1
  if [ -n "$unread" ]; then echo "not measured: $unread"; return 3; fi
  if [ -z "$cuts" ] || grep -qE '^(clocks|ended|slow|lost) ' <<< "$cuts"; then echo "not measured: not every cut can be read"; return 3; fi
  if ! grep -q '^short ' <<< "$cuts"; then echo "not measured: no change was cut short"; return 3; fi
}

# AC-3: <text>: in finish/ and cancel/ the pill is 140 pt (free.tsv) and still there after a click
# between its buttons (middle.tsv), which opened nothing; one click on ✓ left exactly <text> in the
# fixture's emptied field and one done dictation more (done.txt), one on ✕ nothing and none.
pill_buttons_verdict() {
  local pid=$1 d=$2 bad=0 step want n
  for step in finish cancel; do
    pill_across "$d/$step/free.tsv" "$pid" 140 || bad=1
    pill_across "$d/$step/middle.tsv" "$pid" 140 || { echo "$step: a click between the buttons did something"; bad=1; }
    if [ -n "$(frame_of "$d/$step/middle.tsv" "$pid" "Quick panel")" ] || untold "$d/$step/middle.tsv" "$pid" "Quick panel"; then echo "$step: a click between the buttons opened the panel"; bad=1; fi
    if [ "$(cat "$d/$step/clicked" 2> /dev/null)" != yes ]; then echo "$step: its button was not clicked: no point of it outside Hyper's cell"; bad=1; continue; fi
    no_pill "$d/$step/after.tsv" "$pid" || bad=1
    no_press "$d/$step" || bad=1
    if [ "$step" = finish ]; then want=$3 n=1; else want="" n=0; fi
    if ! [ -r "$d/$step/value.txt" ] || [ "$(cat "$d/$step/value.txt")" != "$want" ]; then echo "$step: the fixture's field holds '$(cat "$d/$step/value.txt" 2> /dev/null)', not '$want'"; bad=1; fi
    if [ "$(cat "$d/$step/done.txt" 2> /dev/null)" != "$n" ]; then echo "$step: '$(cat "$d/$step/done.txt" 2> /dev/null)' dictations done, not $n"; bad=1; fi
  done
  return "$bad"
}

# AC-5: in full/ and reduced/ (motion.txt says what macOS asked for), finish/ and cancel/: two
# clicks on the button PILL_GAP_MS apart (gap.txt). None reached the fixture (presses.txt); after ✕
# its selection is as it was, after ✓ the caret is at the end of the pasted words. One more click at
# the same point, a second or more later, does reach it (later.txt). A gap longer than PILL_GAP_MOST
# (a release the system took late, #1221) proves nothing: not measured.
# shellcheck disable=SC2034 # read by rig-live.sh
PILL_GAP_MS=250
PILL_GAP_MOST=350
pill_second_click_verdict() {
  local d bad=0 unread=0 motion step gap n
  for motion in full reduced; do
    if [ "$(cat "$2/$motion/motion.txt" 2> /dev/null)" != "$motion" ]; then echo "not measured: motion is not $motion"; unread=1; continue; fi
    for step in finish cancel; do
      d="$2/$motion/$step"
      gap=$(cat "$d/gap.txt" 2> /dev/null)
      if ! is_count "$gap"; then echo "not measured: $motion, $step: not clicked twice"; unread=1; continue; fi
      if [ "$gap" -gt "$PILL_GAP_MOST" ]; then echo "not measured: $motion, $step: the clicks were $gap ms apart"; unread=1; continue; fi
      no_press "$d" || { echo "($motion, $step)"; bad=1; }
      if [ "$step" = cancel ]; then
        same_focus "$d" after before || { echo "($motion, $step)"; bad=1; }
      else
        n=$(state_of "$d/after.state" text)
        if ! in_front "$d/after.state" || ! [ "${n:-0}" -gt 0 ] || [ "$(state_of "$d/after.state" sel)" != "$n,0" ]; then
          echo "$motion, $step: the caret is not at the end of the pasted words: $(cat "$d/after.state" 2> /dev/null)"
          bad=1
        fi
      fi
      n=$(grep -c . "$d/later.txt" 2> /dev/null)
      if [ "$n" != 1 ]; then echo "$motion, $step: a click a second later reached the fixture ${n:-0} times, not once"; bad=1; fi
    done
  done
  [ "$bad" = 0 ] || return 1
  [ "$unread" = 0 ] || return 3
}

# AC-8: <text>: Hyper at a side edge with the panel open and the cursor in its box. box/: during a
# held dictation the pill is 96 pt, clear of the panel (held.tsv), which stays where before.tsv had
# it; the box then holds <text> (said.txt), the fixture's field nothing. click/: a click on the pill
# of a second one closes the panel and leaves the pill (clicked.tsv); <text> ends on the clipboard
# (clip.txt), and neither in the fixture's field nor in the box when it opens again (said.txt).
pill_beside_panel_verdict() {
  local pid=$1 d=$2 text=$3 bad=0 pill panel step
  [ -s "$d/box/before.tsv" ] || { echo "not measured: the panel's box never had the cursor"; return 3; }
  pill_across "$d/box/held.tsv" "$pid" 96 || bad=1
  pill=$(frame_of "$d/box/held.tsv" "$pid" "Dictation pill")
  panel=$(frame_of "$d/box/held.tsv" "$pid" "Quick panel")
  if [ -z "$panel" ] || [ "$panel" != "$(frame_of "$d/box/before.tsv" "$pid" "Quick panel")" ]; then echo "the panel moved or went: '$panel', was '$(frame_of "$d/box/before.tsv" "$pid" "Quick panel")'"; bad=1; fi
  if [ -n "$pill" ] && [ -n "$panel" ] && echo "$pill $panel" | awk '{ exit !($1 < $5 + $7 && $5 < $1 + $3 && $2 < $6 + $8 && $6 < $2 + $4) }'; then echo "the pill ($pill) and the panel ($panel) overlap"; bad=1; fi
  if [ "$(cat "$d/box/said.txt" 2> /dev/null)" != "$text" ]; then echo "the box holds '$(cat "$d/box/said.txt" 2> /dev/null)', not the dictated words"; bad=1; fi
  pill_across "$d/click/clicked.tsv" "$pid" 96 || { echo "the dictation did not go on after a click on its pill"; bad=1; }
  if [ -n "$(frame_of "$d/click/clicked.tsv" "$pid" "Quick panel")" ] || untold "$d/click/clicked.tsv" "$pid" "Quick panel"; then echo "a click on the pill left the panel open"; bad=1; fi
  if [ "$(cat "$d/click/clip.txt" 2> /dev/null)" != "$text" ]; then echo "the clipboard holds '$(cat "$d/click/clip.txt" 2> /dev/null)', not the dictated words"; bad=1; fi
  if ! [ -r "$d/click/said.txt" ] || [ -n "$(cat "$d/click/said.txt")" ]; then echo "the box, open again, does not read empty: '$(cat "$d/click/said.txt" 2> /dev/null)'"; bad=1; fi
  for step in box click; do
    if ! [ -r "$d/$step/value.txt" ] || [ -n "$(cat "$d/$step/value.txt")" ]; then echo "$step: the fixture's field does not read empty: '$(cat "$d/$step/value.txt" 2> /dev/null)'"; bad=1; fi
  done
  return "$bad"
}

# AC-9: frames.tsv (`rig-windows frames … "Dictation pill"`): the pill came up while Hyper was being
# dragged, moved with him PILL_DRAG_MOST pt or more, and kept its offset within 1 pt in every sample.
PILL_DRAG_MOST=50
pill_dragged_verdict() {
  awk -F'\t' -v most="$PILL_DRAG_MOST" '
    function abs(v) { return v < 0 ? -v : v }
    /^#/ || NF < 9 || $2 == "-" { next }
    { if (!start++) x0 = $2 }
    $6 == "-" { if (!n) before = abs($2 - x0); next }
    {
      if (!n++) { fx = $2; dx = $6 - $2; dy = $7 - $3 }
      off = abs($6 - $2 - dx) > abs($7 - $3 - dy) ? abs($6 - $2 - dx) : abs($7 - $3 - dy)
      if (off > worst) worst = off
      if (abs($2 - fx) > moved) moved = abs($2 - fx)
    }
    END {
      if (!start) { print "not measured: no sample of Hyper"; exit 3 }
      if (!n) { print "no pill in " start " samples"; exit 1 }
      if (before < 2 || moved < most) { printf "not measured: Hyper moved %.0f pt before the pill and %.0f pt with it\n", before, moved; exit 3 }
      printf "%d samples with the pill over %.0f pt; its offset held within %.1f pt\n", n, moved, worst
      exit worst > 1
    }' "$2/frames.tsv" 2> /dev/null || return $?
}

# AC-11: with the pill over the fixture's field: held (held.tsv), a click on its outer part changes
# nothing (clicked.tsv, clicked.state) and does not reach the fixture; the fixture keeps the
# keyboard and its selection then (against before.state) and hands-free (free.state against
# rest.state).
pill_keeps_focus_verdict() {
  local pid=$1 d=$2 bad=0
  pill_across "$d/held.tsv" "$pid" 120 || bad=1
  if [ "$(cat "$d/clicked" 2> /dev/null)" != yes ]; then echo "the pill was not clicked: no point of it outside Hyper's cell"; bad=1; fi
  pill_across "$d/clicked.tsv" "$pid" 120 || bad=1
  if [ -n "$(frame_of "$d/clicked.tsv" "$pid" "Quick panel")" ] || untold "$d/clicked.tsv" "$pid" "Quick panel"; then echo "a click on the pill opened the panel"; bad=1; fi
  pill_across "$d/free.tsv" "$pid" 140 || bad=1
  no_press "$d" || bad=1
  same_focus "$d" held before || bad=1
  same_focus "$d" clicked before || bad=1
  same_focus "$d" free rest || bad=1
  return "$bad"
}

# AC-15: <width>, the display's: the pill in front of Hyper and of the fixture's window that fills
# the screen (full.tsv), and still there, in front of Hyper, once the fixture left full screen, which
# is a change of Space (space.tsv). Not measured when the fixture did not fill the screen or leave.
pill_full_screen_verdict() {
  local pid=$1 d=$2 width=$3 bad=0 full
  full=$(fixture_frame "$d/full.tsv")
  case "$full" in *" ${width:-none}x"*) ;; *) echo "not measured: the fixture did not fill the screen: $full"; return 3 ;; esac
  pill_across "$d/full.tsv" "$pid" 120 || bad=1
  if ! awk -F'\t' -v pid="$pid" '$5 == 1 && $2 == pid && $10 == "Dictation pill" { pill = NR } $5 == 1 && $10 == "Rig live fixture" { fixture = NR } END { exit !(pill && fixture && pill < fixture) }' "$d/full.tsv"; then
    echo "the pill is not in front of the full-screen window"
    bad=1
  fi
  case "$(fixture_frame "$d/space.tsv")" in none | *" ${width}x"*) echo "not measured: the fixture did not leave full screen"; [ "$bad" = 1 ] || return 3 ;; *) pill_across "$d/space.tsv" "$pid" 120 || bad=1 ;; esac
  return "$bad"
}

# The tone plays into the virtual input: <input> and <output> devices, and whether the tone is
# <playing> (1) (design 9).
input_verdict() {
  if [ "$1" = "BlackHole 2ch" ] && [ "$2" = "BlackHole 2ch" ] && [ "$3" = 1 ]; then return 0; fi
  echo "input '$1', output '$2', tone $([ "$3" = 1 ] && echo playing || echo stopped)"
  return 1
}

traced_verdict() {
  if ! is_count "$1"; then
    echo "the number of dictations traced could not be read: '$1'"
    return 1
  fi
  if [ "$1" -lt "$MIN_DICTATIONS" ]; then
    echo "$1 dictations traced, under $MIN_DICTATIONS"
    return 1
  fi
}

# AC-30. <expect> holds one moment a line, `<tag> <selection>` in order, where the selection is
# `<location>,<length>` the field must still have, or `-` for a dictation, which moves the caret.
# Each moment needs exactly one `state <tag> ...` line in the fixture's log, with the fixture
# active, its window key, in front by NSWorkspace (`front=<pid>`), the text field the first
# responder, and the selection expected. Between `mark watch` and `mark unwatch` the log may hold
# no `inactive` or `unkey` line: a moment the fixture lost the front, even if it came back before
# the next state line, is a fault.
focus_verdict() {
  local log=$1 expect=$2 pid=$3 faults=0 tag sel line n
  if ! [ -s "$expect" ]; then
    echo "no moment was expected: nothing was checked"
    return 1
  fi
  if ! [ -s "$log" ]; then
    echo "the fixture's log is empty or missing"
    return 1
  fi
  while read -r tag sel; do
    [ -n "$tag" ] || continue
    n=$(grep -c "^state $tag " "$log")
    if [ "$n" -ne 1 ]; then
      echo "$tag: $n state lines, not one (a moment not reached in time is a failure)"
      faults=$((faults + 1))
      continue
    fi
    line=$(grep "^state $tag " "$log")
    case " $line " in
      *" active=1 "*) ;;
      *) echo "$tag: the fixture is not active: $line"; faults=$((faults + 1)); continue ;;
    esac
    case " $line " in
      *" key=1 "*) ;;
      *) echo "$tag: the fixture's window is not key: $line"; faults=$((faults + 1)); continue ;;
    esac
    case " $line " in
      *" front=$pid "*) ;;
      *) echo "$tag: another app is in front: $line"; faults=$((faults + 1)); continue ;;
    esac
    case " $line " in
      *" responder=text "*) ;;
      *) echo "$tag: the text field is not the first responder: $line"; faults=$((faults + 1)); continue ;;
    esac
    if [ "$sel" != "-" ]; then
      case " $line " in
        *" sel=$sel "*) ;;
        *) echo "$tag: the selection is not $sel: $line"; faults=$((faults + 1)); continue ;;
      esac
    fi
  done < "$expect"
  lost=$(awk '$0 == "mark watch" { w = 1; next } $0 == "mark unwatch" { w = 0; next }
    w && ($1 == "inactive" || $1 == "unkey") { print NR ": " $0 }' "$log")
  if [ -n "$lost" ]; then
    echo "the fixture lost the front while watched, at log line $(echo "$lost" | tr '\n' ' ')"
    faults=$((faults + 1))
  fi
  [ "$faults" -eq 0 ]
}

# Spec 922 AC-18: <turn> is what turn_of says of the question a real Escape stopped, `<thread> 1
# failed:Cancelled`; <before> and <after> are the requests the agent's model had at the Escape and
# once the calendar had been let go.
agent_esc_verdict() {
  local turn=$1 before=$2 after=$3
  case "$turn" in
    *" 1 failed:Cancelled") ;;
    *) echo "the turn is \"$turn\", not cancelled"; return 1 ;;
  esac
  if ! is_count "$before" || [ "$before" -lt 1 ] || [ "$after" != "$before" ]; then
    echo "the agent's model had \"$before\" requests at the Escape and \"$after\" after it"
    return 1
  fi
}

# Spec 922 AC-18a: a real click on "Paste as text" while the agent reads the calendar. <value> is the
# fixture's field after it, <words> the title the card showed; <turn>, <before> and <after> are as for
# agent_esc_verdict; <clip before> and <clip after> are the clipboard around the click.
agent_words_verdict() {
  local value=$1 words=$2 turn=$3 before=$4 after=$5 clip_before=$6 clip_after=$7 bad=0
  if [ -z "$words" ]; then echo "not one word was read from the card"; return 1; fi
  if [ "$(cat "$value" 2> /dev/null)" != "$words" ]; then
    echo "the field holds \"$(head -c 200 "$value" 2> /dev/null)\", not the words \"$words\""
    bad=1
  fi
  agent_esc_verdict "$turn" "$before" "$after" || bad=1
  if [ -z "$clip_before" ] || [ "$clip_after" != "$clip_before" ]; then
    echo "the clipboard held \"$clip_before\" and now \"$clip_after\""
    bad=1
  fi
  return "$bad"
}

# Spec 922 AC-18a: "Paste as text" clicked on a whole answer, then while the agent works with the
# password field focused. <value> is the fixture's field after the first and <words> the card's title;
# <card> is what the card said after the second, <secure> the characters in the password field and
# <clip> the clipboard then.
agent_words_placed_verdict() {
  local value=$1 words=$2 card=$3 secure=$4 clip=$5 bad=0
  if [ -z "$words" ]; then echo "not one word was read from the card"; return 1; fi
  if [ "$(cat "$value" 2> /dev/null)" != "$words" ]; then
    echo "on a whole answer the field holds \"$(head -c 200 "$value" 2> /dev/null)\", not the words \"$words\""
    bad=1
  fi
  case $card in
    *Stopped*"Copied, not pasted: password field"*) ;;
    *) echo "with the password field focused the card says \"$card\""; bad=1 ;;
  esac
  if [ "$secure" != 0 ]; then echo "the password field holds ${secure:-an unread number of} characters"; bad=1; fi
  if [ "$clip" != "$words" ]; then echo "the words were not copied: the clipboard holds \"$clip\""; bad=1; fi
  return "$bad"
}

# Spec 922 R-33: the card of an answer that came after a real key: what it said of its keys, and how many of the
# Returns pressed then reached the fixture.
agent_answered_verdict() {
  [ "$1" = "click 1" ] && return 0
  echo "the answer after a key: \"$1\", not a card to click and the Return for the app"
  return 1
}

# Spec 922 AC-24, R-33: the card of a change after a real arrow pressed while the agent worked, after a
# Return, then after no key: what the card said of its keys (`click` or `held`), how many Returns reached the
# fixture before it came and how many after, and how many to-dos came. <home>: the same in a start of its own,
# with no key but one typed in Home before the request. <back>: the same there, after a key typed in the fixture.
agent_typing_verdict() {
  local typed=$1 entered=$2 quiet=$3 home=${4-} back=${5-} bad=0
  if [ "$home" != "click 0 1 0" ]; then
    echo "after a key in Home alone: \"$home\", not a card to click, a Return for the app and no to-do"
    bad=1
  fi
  if [ "$back" != "held 0 0 1" ]; then
    echo "after a key in another app once Home had closed: \"$back\", not a card with its keys, no Return for the app and one to-do"
    bad=1
  fi
  if [ "$typed" != "click 0 1 0" ]; then
    echo "after a key: \"$typed\", not a card to click, a Return for the app and no to-do"
    bad=1
  fi
  if [ "$entered" != "click 1 1 0" ]; then
    echo "after a Return: \"$entered\", not a card to click, both Returns for the app and no to-do"
    bad=1
  fi
  if [ "$quiet" != "held 0 0 1" ]; then
    echo "after no key: \"$quiet\", not a card with its keys, no Return for the app and one to-do"
    bad=1
  fi
  return "$bad"
}

# agent_event_verdict <early> <click> <late> <told>: spec 922 AC-24, a real Return on the card of an event the
# agent worked out. The first three are early_enter_verdict's. told: the events Google was told of, and those of
# them that are the card's, up to the click, after it, and after the later Return on another card.
agent_event_verdict() {
  local bad=0
  early_enter_verdict "$1" "$2" "$3" || bad=$?
  if [ "$bad" != 3 ] && [ "$4" != "0 0 1 1 1 1" ]; then
    echo "Google was told of '$4', not of nothing before the click, then the card's event once, and once more on the other card"
    bad=1
  fi
  return "$bad"
}

# AC-30: the field holds the dictated text exactly <dictations> times (each landed once, none
# twice), and the clipboard after the run is what it was before, which was readable.
paste_verdict() {
  local value=$1 text=$2 seen=$3 before=$4 after=$5 found
  if ! [ -r "$value" ]; then
    echo "the field's text could not be read"
    return 1
  fi
  if ! is_count "$seen" || [ "$seen" -lt 1 ]; then
    echo "no dictation to look for ($seen)"
    return 1
  fi
  found=$(awk -v t="$text" '{ s = s $0 "\n" } END { n = 0; while ((i = index(s, t)) > 0) { n++; s = substr(s, i + length(t)) } print n }' "$value")
  if [ "$found" != "$seen" ]; then
    echo "the field holds the dictated text $found times, after $seen dictations"
    return 1
  fi
  if [ -z "$before" ]; then
    echo "the clipboard could not be read before the run"
    return 1
  fi
  if [ "$after" != "$before" ]; then
    echo "the clipboard did not come back: it held '$before', it holds '$after'"
    return 1
  fi
}

# AC-30: the press into the secure field was seen (the pill said "Not available in password
# fields"), the secure field holds nothing, and the history has no new dictation. A press never
# seen is not silence: it is a check that did not run.
secure_verdict() {
  local seen=$1 length=$2 before=$3 after=$4
  if [ "$seen" != 1 ]; then
    echo "the press into the secure field was never seen: not run"
    return 1
  fi
  if ! is_count "$length" || ! is_count "$before" || ! is_count "$after"; then
    echo "a reading is missing: secure length '$length', history '$before' then '$after'"
    return 1
  fi
  if [ "$length" -ne 0 ]; then
    echo "the secure field holds $length characters"
    return 1
  fi
  if [ "$after" -ne "$before" ]; then
    echo "the history went from $before to $after dictations"
    return 1
  fi
}

# The bubble's centre in global points, from a window list (`swift scripts/rig-windows.swift list`:
# number, pid, owner, layer, on screen, x, y, width, height, name), by the rule
# scripts/rig-app-start.sh checks it with: a window of the app's pid, on screen, above normal
# windows, square, 64 to 128 points. Prints nothing, and fails, unless exactly one matches. One that
# came or went as the list was read (`?`) is neither there nor gone: status 2.
bubble_centre() {
  local found
  found=$(awk -F'\t' -v pid="$2" '$2 == pid && $5 ~ /^[1?]$/ && $4 > 0 && $8 == $9 && $8 >= 64 && $8 <= 128 { if ($5 == "?") exit 1; print $6 + $8 / 2, $7 + $9 / 2 }' "$1") || return 2
  [ -n "$found" ] && [ "$(echo "$found" | grep -c .)" -eq 1 ] || return 1
  echo "$found"
}

# bubble_still <list> <later list> <pid>: the bubble's centre when both lists find it at the same
# place, so a click there lands on Hyper. A bubble found once is not enough: Hyper can move on its
# own (R-9 places it anew when the screen's usable area changes), and a click at a place it has
# left lands on the desktop (#1221). Prints nothing, and fails, otherwise.
bubble_still() {
  local first
  first=$(bubble_centre "$1" "$3") || return 1
  [ "$(bubble_centre "$2" "$3")" = "$first" ] || return 1
  echo "$first"
}

# AC-31: the window numbers to capture, from the same list: the bubble's (the rule above), and the
# pill's panel, which holds the pill and the cards (the app's one other window on screen above
# normal windows, the black dictation pill of spec 1364 apart). Each prints nothing, and fails, unless exactly one window matches.
bubble_window() {
  local found
  found=$(awk -F'\t' -v pid="$2" '$2 == pid && $5 ~ /^[1?]$/ && $4 > 0 && $8 == $9 && $8 >= 64 && $8 <= 128 { if ($5 == "?") exit 1; print $1 }' "$1") || return 1
  [ -n "$found" ] && [ "$(echo "$found" | grep -c .)" -eq 1 ] || return 1
  echo "$found"
}
# panel_windows prints `?` for one that came or went as the list was read.
panel_windows() { awk -F'\t' -v pid="$2" '$2 == pid && $5 ~ /^[1?]$/ && $4 > 0 && $8 != $9 && $10 != "Dictation pill" { print ($5 == 1 ? $1 : "?") }' "$1"; }
panel_window() {
  local found
  found=$(panel_windows "$1" "$2")
  case "$found" in *\?*) return 1 ;; esac
  [ -n "$found" ] && [ "$(echo "$found" | grep -c .)" -eq 1 ] || return 1
  echo "$found"
}

# moment <tag> <selection|->: needs `fx`, `flog` and `expect` from the caller. The moment is
# expected; if the fixture wrote no state line for it within 5 s, a second moment `<tag>-late`
# is expected too, which no state line ever answers: a state that arrives late describes a later
# moment than the one named, so it is a fault, not a pass (review 1 of PR 959).
moment() {
  echo "$1 $2" >> "$expect"
  fx "state $1"
  # shellcheck disable=SC2329 # called through until_n
  has_state() { grep -q "^state $1 " "$flog"; }
  if ! until_n 5 has_state "$1"; then
    echo "$1-late -" >> "$expect"
    say "#   the fixture wrote no state for $1 in 5 s"
  fi
}

# Every dictation the run's store holds, whatever its state (a press cancelled or failed while a
# password field had the focus still left a row), plus every trace (review 1 of PR 959).
recorded_count() {
  sql "SELECT (SELECT count(*) FROM dictations) + (SELECT count(*) FROM trace)"
}

# live_close <list>: the verdict, then the report's last line. A verdict that failed without
# adding a `not ok` (a list empty or unreadable) still makes the exit line non-zero, so the
# ledger never reads such a run as green (review 1 of PR 959).
# A check awaiting a slice (rig/awaiting-checks.txt) that reported its `not ok` does not turn the
# exit line red: the verdict alone decides then (spec 1049, slice 1).
# Issue 1156: <no soak> `true` for a run started with --no-soak, which was not asked for the soak,
# idle or budgets: the verdict leaves those three out, as the workflow's does (judged_quarantine),
# so their `# SKIP` lines (not run, never passed) do not turn the exit line red. They must still be
# reported once, and a `not ok` of theirs is red still. A run with the soak (the default, `false`)
# never leaves them out.
live_close() { # <list> [no soak: true|false]
  local t red=0
  live_verdict "$1" "$(judged_quarantine "${2:-false}" "")" > /dev/null || red=1
  for t in $RETRY_LEAVES_OUT; do grep -qx "not ok $t" "$tap" && red=1; done
  if [ "$red" -ne 0 ]; then
    [ "$failures" -ne 0 ] || failures=1
  else
    failures=0
  fi
  say "# exit $failures"
}

# AC-32: what a nightly run does with its tracking issue, from its verdict (`red`, `green`, or
# `unreliable`: green only on the retry)
# and the number of the open tracking issue (empty for none): `open`, `comment <n>`, `close <n>`
# or `nothing`. Anything else is refused (status 1), so a broken lookup never closes an issue.
tracking_action() {
  local verdict=$1 open=$2
  if [ -n "$open" ] && ! is_count "$open"; then
    echo "the open issue's number could not be read: '$open'" >&2
    return 1
  fi
  case "$verdict" in
    # A night green only on the retry (R-10) opens or adds to the issue too, to list what was
    # unreliable; the next night green at the first try closes it.
    red | unreliable) if [ -n "$open" ]; then echo "comment $open"; else echo open; fi ;;
    green) if [ -n "$open" ]; then echo "close $open"; else echo nothing; fi ;;
    *)
      echo "no verdict: '$verdict'" >&2
      return 1
      ;;
  esac
}

# AC-32: the tracking issue's words for one report: each check that was not green, by its name
# and `failed` or `not measured`, and how many were ok. Check names and numbers only: reason
# lines are never copied, since one may quote a page.
tracking_body() { # <report> [unreliable checks, one a line] [broken lists]
  if [ -n "${3:-}" ] && [ -s "$3" ] && grep -qx "live::quarantine_list" "$3"; then
    echo "- live::quarantine_list: failed (.config/quarantine.txt fails its check)"
  fi
  if [ -n "${2:-}" ] && [ -s "$2" ]; then
    sed -n 's/^\([a-z_]*\)$/- live::\1: unreliable (red, then ok on the retry)/p' "$2"
  fi
  # A check awaiting a slice (rig/awaiting-checks.txt) is named as such, not as failed; whether
  # its line is red is live_verdict's to say, in the night's word. A `not ok` a verdict wrote for
  # it, because it did not report once (the next line says so), is a failure all the same.
  awk -v awaiting=" $(awaiting_names live 2> /dev/null | tr '\n' ' ') " '
    function flush(failed) {
      if (held != "") print "- live::" held (failed ? ": failed" : ": not ok, awaiting the slice that makes it pass")
      held = ""
    }
    held != "" { flush($0 ~ /^#   reported [0-9]+ times, not once$/) }
    /^not ok / && $0 == "not ok " $3 && index(awaiting, " " $3 " ") { n++; held = $3; next }
    /^not ok / { n++; if ($3 ~ /^[a-z_]+$/) print "- live::" $3 ": failed"; else print "- a check whose name is not a check name: failed"; next }
    /^ok [^ ]+ # SKIP/ { n++; if ($2 ~ /^[a-z_]+$/) print "- live::" $2 ": not measured"; else print "- a check whose name is not a check name: not measured"; next }
    /^ok / { n++; good++ }
    END { flush(0); printf "\n%d of %d checks ok\n", good, n }
  ' "$1"
}

# R-10 and design 9: the one retry. <first> and <second> reports; prints, one a line, each check
# that was `not ok` or not measured in the first and `ok` in the second: unreliable, listed in the
# tracking issue. Two such nights in seven days put the check in quarantine (by a person, with an
# owner and an end date; scripts/ci-quarantine.sh holds the entry).
unreliable_checks() {
  local name
  grep -E '^not ok |^ok [^ ]+ # SKIP ' "$1" | sed -e 's/^not ok //' -e 's/^ok //' -e 's/ .*//' | sort -u \
    | while read -r name; do
      if grep -qx "ok $name" "$2"; then echo "$name"; fi
    done
}

# open_times <perf log> <mark>: each click on Hyper (`click`) to the first frame after it (<mark>:
# `drawn sheet` for the web panel, `drawn panel` for the native one), in ms, one a line, in order.
open_times() {
  [ -r "$1" ] || return 0
  sort -t "$(printf '\t')" -k2,2n "$1" | awk -F '\t' -v mark="$2" '
    $1 == "click" { click = $2; open = 1 }
    $1 == mark && open { printf "%.1f\n", ($2 - click) / 1e6; open = 0 }'
}
# AC-13, R-18: OPEN_MS_STARTS starts of the app for each panel, each with its first open and then
# OPEN_MS_OPENS ordinary ones. A block is one start, since a first open needs a fresh one.
OPEN_MS_STARTS=6
OPEN_MS_OPENS=10
# One refresh of a 60 Hz display.
OPEN_MS_MARGIN=16.7
# open_sides <n>: the panels in the order of the nth pair of starts. They take turns, and turns at
# going first, so a runner that slows down or speeds up favours neither.
open_sides() { if [ $(($1 % 2)) = 1 ]; then echo web; echo native; else echo native; echo web; fi; }
# panel_open_verdict <folder>: AC-13, from open-ms-<web|native>-<start>.tsv there (open_times). Red
# when the native panel's ordinary opens are slower at the median by more than OPEN_MS_MARGIN, or
# when an open is missing: a start short of one may have lost its first. The first opens are
# reported, never judged: with six a side, two equal panels can differ by 114 to 153 ms (the
# simulation of 25 December 2026, in #1330). Always says both medians and their difference; the interval is
# a bootstrap's, the opens drawn again 4000 times, with no regard to which start they came from. Slice 7 takes the web panel away; its recorded
# numbers (docs/results/) then stand in for the first side.
panel_open_verdict() {
  python3 -I - "$1" "$OPEN_MS_STARTS" "$OPEN_MS_OPENS" "$OPEN_MS_MARGIN" << 'PY'
import random, statistics, sys

folder, starts, opens, margin = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), float(sys.argv[4])
first, rest, short = {"web": [], "native": []}, {"web": [], "native": []}, False
for side in first:
    for start in range(1, starts + 1):
        try:
            with open(f"{folder}/open-ms-{side}-{start}.tsv") as f:
                times = [float(line) for line in f]
        except (OSError, ValueError):
            times = []
        if len(times) != opens + 1:
            print(f"{side}, start {start}: {len(times)} of {opens + 1} opens timed")
            short = True
            continue
        first[side].append(times[0])
        rest[side] += times[1:]
draw = random.Random(1)


def say(what, times):
    web, native = times["web"], times["native"]
    if not web or not native:
        print(f"{what}: nothing to compare")
        return 0
    median = statistics.median
    slower = median(native) - median(web)
    again = sorted(
        median(draw.choices(native, k=len(native))) - median(draw.choices(web, k=len(web)))
        for _ in range(4000))
    count = f"{len(web)} each" if len(web) == len(native) else f"{len(web)} and {len(native)}"
    what = what.replace("N each", count)
    print(f"{what}: web median {median(web):.1f} ms, native {median(native):.1f}; native slower by "
          f"{slower:.1f} ms (95% interval {again[99]:.1f} to {again[3899]:.1f})")
    return slower


slower = say("ordinary opens, N each", rest)
say("first opens, N each, not judged", first)
if slower > margin:
    print(f"the native panel is slower by more than one frame ({margin} ms)")
sys.exit(1 if short or slower > margin else 0)
PY
}

# PANEL_LOOK_PERMILLE: the panel's own limit, about a row's icon, since what changes with the day is
# left out. panel_look_ignored <tree>: what that is (AC-12), from the reader's lines, as the window
# tool's compare takes it: the window's width, then `x,y,w,h` from its top left for the header's date
# (up to the Open button, so a longer date is covered), the event's time and words (up to Join) and
# the right end of the mail row's first line, its age. Fails when one of them is not in the tree.
# shellcheck disable=SC2034 # read by rig-live.sh
PANEL_LOOK_PERMILLE=3
panel_look_ignored() {
  jq -ers '
    def by(f): [.[] | select((.frame | type) == "array" and f)][0].frame;
    by(.role == "AXWindow") as $w | by(.id == "date") as $d | by(.id == "open-home") as $o
    | by((.id // "") | startswith("row:event:")) as $e | by((.id // "") | startswith("join:event:")) as $j
    | by((.id // "") | startswith("row:mail:")) as $m
    | if ([$w, $d, $o, $e, $j, $m] | any(. == null)) then empty else
      [[$d[0], $d[1], $o[0] - $d[0], $d[3]], [$e[0], $e[1], $j[0] - $e[0], $e[3]], [$m[0] + $m[2] - 96, $m[1], 96, ([$m[3], 28] | min)]]
      | map("\(.[0] - $w[0]),\(.[1] - $w[1]),\(.[2]),\(.[3])") | "\($w[2]) \(join(" "))" end' "$1" 2> /dev/null
}

# AC-31: the native look. <results> holds one line a window of LOOK_WINDOWS, `<name> <result>`, as
# rig-live.sh writes it from `swift scripts/rig-windows.swift compare <capture> <approved>`:
# `diff <differing pixels> <pixels>`, `size <capture WxH> <approved WxH>`, `no-capture` or
# `no-approved`. Other windows and another limit are given as <windows> and <permille>. A window over LOOK_MAX_PERMILLE thousandths of changed pixels, or of another size,
# is red; a window with no capture, no approved image, or no readable result is not measured
# (status 3), never green. Says each window's result on stdout.
LOOK_WINDOWS="bubble pill card"
LOOK_MAX_PERMILLE=10
look_verdict() {
  local status=0 w line differing pixels most=${3:-$LOOK_MAX_PERMILLE}
  for w in ${2:-$LOOK_WINDOWS}; do
    line=$(awk -v w="$w" '$1 == w { $1 = ""; sub(/^ /, ""); print; exit }' "$1" 2> /dev/null)
    case "$line" in
      "diff "*)
        read -r _ differing pixels <<< "$line"
        if ! is_count "$differing" || ! is_count "$pixels" || [ "$pixels" -eq 0 ]; then
          echo "$w: not measured: the comparison said '$line'"
          [ "$status" -eq 1 ] || status=3
        elif [ $((differing * 1000)) -gt $((pixels * most)) ]; then
          echo "$w: $differing of $pixels pixels changed, over $most in 1000"
          status=1
        else
          echo "$w: $differing of $pixels pixels changed"
        fi
        ;;
      flat*)
        echo "$w: captured blank, one or two colours for 3 s (colours per capture:${line#flat}): the window is on screen but not drawn"
        status=1
        ;;
      "size "*)
        read -r _ differing pixels <<< "$line"
        echo "$w: captured at $differing pixels, the approved image is $pixels"
        status=1
        ;;
      *)
        echo "$w: not measured: ${line:-no result}"
        [ "$status" -eq 1 ] || status=3
        ;;
    esac
  done
  return "$status"
}

# Design 9: idle, with wide limits on a shared runner, to catch a leak or a busy loop; the budget
# itself stays with layer 7 and the M runs. <kib>: the app's and its WebKit helpers' physical
# footprint; <cpu>: their processor time over the sample, in percent of one core.
IDLE_LIVE_KIB=133120
IDLE_LIVE_CPU=2.00
# memory_total <app pid>: reads "pid kib" lines and prints the app's memory with its WebKit helpers,
# in KiB; prints nothing when the app or any helper was not read, or no helper was found (a WebKit
# app always has one; trial 9 read the app alone, 24 MB), so the soak and idle say not measured.
memory_total() {
  awk -v app="$1" '
    { if ($2 !~ /^[0-9]+$/) bad = 1; else total += $2; if ($1 == app) seen = 1; else helpers++ }
    END { if (!bad && seen && helpers > 0) print total }'
}

# needs_retry <checks> <report> <quarantined>: status 0 when a check the retry runs again is red
# (not ok, not measured or not reported once), leaving out the quarantined checks and the three the
# retry leaves out: a red soak gains nothing from a second try (review 2 of PR 962), nor does a crash file.
needs_retry() {
  local tap=$2 failures=0
  ! live_verdict "$1" "$3 $RETRY_LEAVES_OUT crash_files" > /dev/null 2>&1
}

# with_lock <report of --lock> <the night's report>: the lock's own line goes into the night's, before its
# exit line; a run that gave none is red (#1630). The check is on no list, so its line alone says it.
with_lock() {
  local line
  line=$(grep -E '^(not )?ok sleep_ends_a_meeting( # SKIP .*)?$' "$1" 2> /dev/null)
  [ "$(printf '%s\n' "$line" | grep -c .)" = 1 ] || line="not ok sleep_ends_a_meeting"
  # A try cut short by its step's limit has no exit line.
  { grep -v '^# exit ' "$2"; echo "$line"; grep '^# exit ' "$2" || true; } > "$2.new" && mv "$2.new" "$2"
}

# red_by_hand <report> <unreliable> <quarantined>: on a run started by hand no retry turns a red into a pass:
# each unreliable check is `not ok` in the report again, with the reason, and is named on stdout. A quarantined
# one is left as it is (R-10); so is an awaiting one, whose `ok` is red already and whose `not ok` would not be.
red_by_hand() {
  local t left why="red at the first try and ok on the retry: red on a run started by hand"
  left=" $(echo "$3" | tr '\n' ' ') $(awaiting_names live 2> /dev/null | tr '\n' ' ') "
  while read -r t; do
    if [ -z "$t" ] || [[ "$left" == *" $t "* ]] || ! grep -qx "ok $t" "$1"; then continue; fi
    awk -v t="$t" -v why="$why" '$0 == "ok " t { print "not ok " t; print "#   " why; next } /^# exit / { $0 = "# exit 1" } { print }' "$1" > "$1.new" \
      && mv "$1.new" "$1"
    echo "::error::live::$t was $why"
  done < "$2"
}

# judged_quarantine <no soak: true|false> <quarantined>: the checks a verdict leaves out. A hand
# start without the soak leaves out the three it never ran; a night (no soak false) never does.
judged_quarantine() {
  echo "$2"
  if [ "$1" = true ]; then echo "$RETRY_LEAVES_OUT" | tr ' ' '\n'; fi
}

# crash_files <work> <system reports folder> <mark>: the crash files of the job: the app's own
# (each run's logs/crashes) and the system's reports since <mark> of a HyperMe process or of a
# WebKit helper (only the app uses WebKit on the runner; a helper that crashes and starts again
# would read as less memory).
crash_files() {
  {
    find "$1" -path '*/logs/crashes/*' -type f 2> /dev/null
    find "$2" -newer "$3" \( -iname 'hyperme*' -o -iname 'com.apple.WebKit.*' \) 2> /dev/null
  } | grep -c . || true
}

# no_crash_files <count>: a line of its own when there are any, or when they could not be counted: for the part
# that has no soak, whose verdict counts those of its own job (design 9.3). On no list, like the lock's.
no_crash_files() {
  if ! is_count "$1"; then not_ok crash_files "the crash files could not be counted ('$1')"
  elif [ "$1" -gt 0 ]; then not_ok crash_files "$1 crash files during the run"; fi
}

# The checks the retry leaves out (design 9), each reported as not measured, never ok: a red soak
# on the first try stays red after merge_reports, since the retry's line is a skip.
# shellcheck disable=SC2034 # read by scripts/rig-live.sh
RETRY_LEAVES_OUT="soak idle budgets"
report_left_out() { ! check_wanted "$1" || report_measured "$1" 3 "not measured: not run on the retry (design 9)"; }
# #1630: a run of named checks (--only), after a night that was red in a few. Each of these stands on a start
# of its own, so the other starts are left out; run 1 is always made, since the later ones use what it finds.
live_only=""
# live_starts_of <check>: the starts of the app it is read from; fails for one that cannot be run by its name.
live_starts_of() {
  case "$1" in
    bubble_countdown) echo countdown ;;
    meeting_card_takes_no_stray_return) echo meeting-card ;;
    early_enter_goes_to_the_app | early_number_goes_to_the_app) echo early-enter ;;
    recording_sign_is_always_there) echo meeting-sign ;;
    black_pill_held | black_pill_cut_short | black_pill_buttons | black_pill_second_click | black_pill_beside_panel | black_pill_dragged | black_pill_keeps_focus | black_pill_full_screen) echo black-pill black-pill-reduced ;;
    nothing_recorded_before_yes | each_side_in_its_own_file | dictation_inside_a_meeting | stops_after_hang_up | killed_while_recording) echo real-streams real-streams-killed ;;
    lost_sound_comes_back) echo real-freeze ;;
    agent_card_keeps_focus | agent_esc_cancels | agent_words_pasted | agent_words_placed | agent_answer_after_typing | agent_event_takes_return) echo run2l run2l-agent ;;
    agent_card_after_typing) echo run2l run2l-agent run2l-home ;;
    agent_card_picture) echo run2l run2l-picture ;;
    *) return 1 ;;
  esac
}
# Pictures for a person to look at, which no check reads: asked for by name beside a check, and never taken
# by a night, by its retry or by a run of a part.
LIVE_PICTURES=" agent_card_picture "
picture_wanted() { [[ "$LIVE_PICTURES" == *" $1 "* && "$live_only" == *" $1 "* ]]; }
# live_ask_only <list> <new list> <names>: writes the list of a run of these checks; fails, saying which, for a
# name that is on no list, that cannot be run by its name, or that comes twice, and with no name at all.
live_ask_only() {
  local t seen=" "
  : > "$2"
  for t in $3; do
    [[ "$LIVE_PICTURES" == *" $t "* ]] || live_names "$1" | grep -qx "$t" || { echo "'$t' is not a check of $1"; return 1; }
    live_starts_of "$t" > /dev/null || { echo "'$t' cannot be run by its name (live_starts_of)"; return 1; }
    case "$seen" in *" $t "*) echo "'$t' twice"; return 1 ;; esac
    seen="$seen$t "
    [[ "$LIVE_PICTURES" == *" $t "* ]] || echo "live::$t" >> "$2"
  done
  [ -s "$2" ] || { echo "no check was named"; return 1; }
  live_only=$seen
}
# The night's two parts, each on a Mac of its own, so that each has room for its own retry (design 9.3).
run_part=""
# live_part <list> <part>: the lines of that part's checks.
live_part() { awk -v want="$2" '/^# == part [a-z]+$/ { part = $4; next } part == want && /^live::/' "$1"; }
# live_part_of_start <start>: the part whose checks stand on it. Run 1 is made in both.
live_part_of_start() {
  case "$1" in
    open-ms-* | run3 | real-streams | real-streams-killed | real-freeze) echo long ;;
    *) echo desk ;;
  esac
}
# live_ask_part <list> <part> <new list> <new awaiting list>: a run of that part's checks only. What the other
# part awaits is no fault of this one; a name of no check at all stays, and is red.
live_ask_part() {
  local others
  live_part "$1" "$2" > "$3"
  [ -s "$3" ] || { echo "no check of $1 is in a part '$2'"; return 1; }
  run_part=$2
  live_only=" $(live_names "$3" | tr '\n' ' ')"
  others=" $(live_names "$1" | grep -vxF "$(live_names "$3")" | tr '\n' ' ')"
  if [ -r "$AWAITING" ]; then
    awk -v others="$others" '{ name = $1; sub(/^live::/, "", name) } !(name != $1 && index(others, " " name " "))' "$AWAITING" > "$4"
    AWAITING=$4
  fi
}
# check_wanted <check>, start_wanted <start>: whether this run is to report it, or to make it.
check_wanted() { [ -z "$live_only" ] || [[ "$live_only" == *" $1 "* ]]; }
start_wanted() {
  local t
  if [ -z "$live_only" ] || [ "$1" = run1 ]; then return 0; fi
  if [ -n "$run_part" ]; then [ "$(live_part_of_start "$1")" = "$run_part" ]; return; fi
  for t in $live_only; do
    [[ " $(live_starts_of "$t") " == *" $1 "* ]] && return 0
  done
  return 1
}
# After the soak: settle, then sample the processor time over this long.
# shellcheck disable=SC2034 # read by scripts/rig-live.sh
IDLE_SETTLE_S=30
# shellcheck disable=SC2034 # read by scripts/rig-live.sh
IDLE_SAMPLE_S=60
# idle_cpu_pct <cpu seconds before> <after> <window seconds>: the processes' share of one core over
# the window, as a percentage with two decimals. Prints nothing when a sample is missing or not a
# number, or the second is smaller (a sampled process left inside the window): idle_verdict then says not
# measured, never 0% (#1002).
idle_cpu_pct() {
  local number='^[0-9]+(\.[0-9]+)?$'
  [[ "$1" =~ $number ]] && [[ "$2" =~ $number ]] || return 0
  awk -v a="$1" -v b="$2" -v s="$3" 'BEGIN { d = b - a; if (d < 0) exit; printf "%.2f", d * 100 / s }'
}

idle_verdict() {
  local kib=$1 cpu=$2
  if ! is_count "$kib" || ! [[ "$cpu" =~ ^[0-9]+(\.[0-9]+)?$ ]]; then
    echo "not measured: memory '$kib' KiB, processor '$cpu'%"
    return 3
  fi
  if [ "$kib" -gt "$IDLE_LIVE_KIB" ] || awk -v c="$cpu" -v l="$IDLE_LIVE_CPU" 'BEGIN { exit !(c > l) }'; then
    echo "idle at $kib KiB and $cpu%, over $IDLE_LIVE_KIB KiB or $IDLE_LIVE_CPU%"
    return 1
  fi
  echo "idle at $kib KiB and $cpu%"
}

# Design 4.1: the budget report (`hyperme-quality budgets --require key_down --json <json>`) on the
# run's own traces, with its <exit> status. Key-down must be measured: too few rows or none is red.
# Its value against the owner's thresholds is said, not red: a shared runner is not his Mac, and
# the budget stays with layer 7 (design 9). A report that could not read, or wrote nothing, is not
# measured.
budgets_verdict() {
  local json=$1 status
  if [ "$2" = 2 ] || [ ! -s "$json" ]; then
    echo "not measured: the budget report could not read the run's traces (exit $2)"
    return 3
  fi
  status=$(jq -r '.periods[0].measures.key_down.status // "missing"' "$json" 2> /dev/null)
  local said
  said=$(jq -r '.periods[0].measures.key_down | "key-down \(.count // "?") rows, median \(.p50_ms // "?") ms, 90th percentile \(.p90_ms // "?") ms"' "$json" 2> /dev/null)
  case "$status" in
    ok) echo "$said" ;;
    red) echo "$said: over the owner's thresholds on this runner, said and not red (design 9)" ;;
    *)
      echo "key-down $status in the run's own traces (--require key_down)"
      return 1
      ;;
  esac
}

# Design 9 and R-10: the report the night is judged on after the one retry. <checks> lists the
# checks; <first> and <retry> are the two runs' reports. Each check's line comes from the first run
# when it was `ok` there, else from the retry when the retry reported it, else the first's. Reason
# lines are left out (the evidence keeps both reports). `# exit N` last, from the merged lines.
# Issue 1156: <no soak> `true` for a hand start without the soak: a skip of the three checks it was
# not asked for does not turn the exit line red (as in live_close); any other line of them does.
# Spec 1049, slice 1 and issue 1166: an awaiting check (rig/awaiting-checks.txt) is held as
# live_verdict holds it: its own single `not ok` leaves `# exit` at 0; its `ok`, a skip, or a
# `not ok` a verdict wrote for it (not reported once) turns it to 1. A list that cannot be read
# awaits nothing.
merge_reports() { # <checks> <first> <retry> [no soak: true|false]
  local t line first retry n bad=0 unreported awaiting names
  awaiting="  "
  if names=$(awaiting_names live 2> /dev/null); then awaiting=" $(echo "$names" | tr '\n' ' ') "; fi
  echo "# live"
  for t in $(live_names "$1"); do
    first=$(grep -E "^(not )?ok $t( # SKIP .*)?\$" "$2" || true)
    n=$(printf '%s' "$first" | grep -c . || true)
    retry=$(grep -E "^(not )?ok $t( # SKIP .*)?\$" "$3" | head -1 || true)
    if [ "$n" -eq 1 ] && [ "$first" = "ok $t" ]; then
      line=$first
    elif [ "$n" -le 1 ] && [[ " $RETRY_LEAVES_OUT " == *" $t "* ]]; then
      # The retry leaves it out: the first try's line, red or not measured, stands (review 2 of PR 962).
      line=$first
    elif [ "$retry" = "ok $t" ]; then
      line=$retry
    elif [ "$n" -gt 1 ]; then
      # Reported more than once at the first try, and not ok on the retry (review 1 of PR 962).
      line="not ok $t"
    elif [ -n "$first" ] && [[ "$first" == "not ok $t" ]]; then
      # A red first try stays red: a retry's skip does not turn a failure into "not measured".
      line=$first
    else
      line=${retry:-$first}
    fi
    [ -n "$line" ] || continue
    echo "$line"
    # A `not ok` a verdict wrote for a check that did not report keeps its reason line, so an
    # awaiting check that never ran stays red after the merge (spec 1049, slice 1).
    unreported=0
    if [ "$line" = "not ok $t" ] && { [ "$line" = "$first" ] && not_reported "$2" "$t" || { [ "$line" = "$retry" ] && not_reported "$3" "$t"; }; }; then
      echo "#   reported 0 times, not once"
      unreported=1
    fi
    if [[ "$awaiting" == *" $t "* ]]; then
      [ "$line" = "not ok $t" ] && [ "$unreported" = 0 ] || bad=1
    else
      case "$line" in
        "ok $t") ;;
        "ok $t # SKIP "*) [ "${4:-false}" = true ] && [[ " $RETRY_LEAVES_OUT " == *" $t "* ]] || bad=1 ;;
        *) bad=1 ;;
      esac
    fi
  done
  # A crash file at the first try stays: the retry's own run says nothing of it.
  if grep -qx "not ok crash_files" "$2" 2> /dev/null; then echo "not ok crash_files"; bad=1; fi
  # #1221: how the click in a start ended, on each try: a retry never takes a stuck one away.
  sed -n 's/^#   #1221: /#   #1221, first try: /p' "$2" 2> /dev/null
  sed -n 's/^#   #1221: /#   #1221, retry: /p' "$3" 2> /dev/null
  echo "# exit $bad"
}

# not_reported <report> <check>: 0 when the report's `not ok <check>` is one a verdict wrote
# because the check did not report exactly once (its next line says so).
not_reported() {
  awk -v t="$2" 'after && /^#   reported [0-9]+ times, not once$/ { found = 1 } { after = ($0 == "not ok " t) } END { exit !found }' "$1"
}

# The night's word, for the tracking issue (AC-32) and the run's conclusion: `red` when the final
# report (the first run's, or merge_reports' after the retry) is red under live_verdict with the
# <quarantined> checks; else `unreliable` when <unreliable> (unreliable_checks' list) names any
# check; else `green`.
night_word() { # <checks> <final report> <unreliable> <quarantined>
  local tap=$2 failures=0
  if ! live_verdict "$1" "$4" > /dev/null 2>&1; then
    echo red
  elif [ -s "$3" ] && grep -q . "$3"; then
    echo unreliable
  else
    echo green
  fi
}

# #1191: a real trackpad flick in History (`gesture scroll`), recorded by the page once a frame
# while it ran. Each recording is JSON: {"posted": the helper's last line, "wheel": wheel events
# the page saw, "frames": [[ms, scrollTop, viewport height, list top, list bottom, [[key, top,
# height], ...]], ...]}, every position in points from the scroller's top, the entries being the
# rows and day headings in view. <down> a flick towards the end over rows not yet drawn; <up> the
# same flick back over the rows it measured; <cold> the same flick up from deep in the list, over
# rows never drawn, whose heights the list only estimated; <seen> the keys of the rows drawn before
# the cold flick while the list loaded (a JSON list). With the warm flicks' rows, those are the
# rows drawn before the cold flick reached them: the cold stretch is the flick's travel until the
# first of them comes into view, and it must be at least FLICK_MIN_COLD of the flick's measured
# travel, or the flick was not cold and is not measured (a long momentum that ends over warm rows
# is still measured). In every frame the rows neither overlap
# nor leave a gap in the viewport; between frames the first row in view never moves against the
# flick (FLICK_SLACK_PT), nor jumps with it (FLICK_JUMP_PT, below); <cold> covers at least
# FLICK_MIN_SHARE of <up>'s distance, so measuring rows on the way does not cut the momentum short.
# A flick that moved under FLICK_MIN_PT, or a recording with too few frames, is not measured.
#
# A jump with the flick (#1273): the list corrects its rows and its scroll position in one step, so
# a correction kept leaves the rows moving as the flick does and only the scroll position is off the
# flick's step; one whose scroll was lost leaves the scroll position on the flick's step and the
# rows off it. So in a pair of frames where the row's move and the scroll's differ by over
# FLICK_JUMP_PT, the row's must be the nearer of the two to a step of the flick: one of the three
# pairs before or after where both agree, twice that (a frame dropped; the least likely) or none (a
# frame with no scroll). A correction kept while the flick runs can still show as red, when it is as
# large as the step or as small as the flick's own unevenness: the list makes one only near its top
# (HistoryList.svelte), so these flicks stay away from there, and one that reaches the top has a
# rule of its own (flick_top_verdict). A lost correction taller than the viewport leaves no row in both frames: red when
# the list scrolled under half the viewport between them.
FLICK_SLACK_PT=0.5
FLICK_JUMP_PT=1.5
FLICK_MIN_PT=200
FLICK_MIN_SHARE=0.9
FLICK_MIN_COLD=0.5
flick_stats() { # <recording> <direction 1|-1>
  jq -c --argjson dir "$2" --argjson slack "$FLICK_SLACK_PT" --argjson jump "$FLICK_JUMP_PT" '
    def tops: map({key: .[0], value: .[1]}) | from_entries;
    .frames as $f
    | [range(1; $f | length) as $i
        | ($f[$i - 1][5] | tops) as $a | ($f[$i][5] | tops) as $b
        | ([$f[$i - 1][5][] | select(.[1] >= 0) | .[0] | select($b[.] != null)] | first) as $k
        | if $k == null then {lost: $i} else {i: $i, moved: ($a[$k] - $b[$k]), scrolled: ($f[$i][1] - $f[$i - 1][1])} end] as $pairs
    | [$pairs[] | select(.moved != null and (.moved | fabs) > $slack and (.moved - .scrolled | fabs) > $jump)
        | . as $p
        | ([$pairs[] | select(.moved != null and (.i - $p.i | fabs) <= 3 and (.moved - .scrolled | fabs) <= $jump) | [.moved, 0], [2 * .moved, $jump]] + [[0, 0]]) as $steps
        | def off($pt): [$steps[] | (.[0] - $pt | fabs) + .[1]] | min; .
        | select(off($p.moved) >= off($p.scrolled))] as $jumps
    | [$f | to_entries[] | .key as $i | .value as $fr
        | ($fr[5] | sort_by(.[1])) as $e
        | ([$fr[3], 0] | max) as $lo | ([$fr[4], $fr[2]] | min) as $hi
        | [range(1; $e | length) as $j | select($e[$j][1] < $e[$j - 1][1] + $e[$j - 1][2] - $slack) | "\($e[$j - 1][0]) and \($e[$j][0])"] as $over
        | [range(1; $e | length) as $j | select($e[$j][1] > $e[$j - 1][1] + $e[$j - 1][2] + $slack) | "\($e[$j - 1][0]) and \($e[$j][0])"] as $gaps
        | (if ($e | length) == 0 then $hi > $lo
           else ($e[0][1] > $lo + $slack) or ($e[-1][1] + $e[-1][2] < $hi - $slack) end) as $edge
        | select(($over | length) > 0 or ($gaps | length) > 0 or $edge)
        | {frame: $i, over: $over, gaps: $gaps, edge: $edge}] as $bad
    | {frames: ($f | length), wheel: .wheel, posted: .posted,
       moved: ([$pairs[] | .moved // 0] | add // 0),
       lost: ([$pairs[] | select(.lost)] | length),
       against: ([$pairs[] | select(.moved != null and .moved * $dir < -$slack)] | first),
       jumped: ($jumps | first),
       swapped: ([$pairs[] | select(.lost) | .lost as $i | ($f[$i][1] - $f[$i - 1][1]) as $by
         | select(($by | fabs) < $f[$i][2] / 2) | {i: $i, by: $by}] | first),
       bad: ($bad | first), badcount: ($bad | length)}' "$1" 2> /dev/null
}
flick_verdict() { # <down> <up> <cold> <seen>
  local name file dir stats red=0 moved=() i=0 cold
  jq -e 'type == "array"' "${4:-}" > /dev/null 2>&1 || { echo "not measured: no list of the rows drawn before at '${4:-}'"; return 3; }
  [ -r "$1" ] && [ -r "$2" ] && [ -r "$3" ] && cold=$(jq -rn --slurpfile seen "$4" --slurpfile down "$1" --slurpfile up "$2" --slurpfile cold "$3" --argjson least "$FLICK_MIN_COLD" '
    ([$seen[0][], ($down[0], $up[0] | .frames[][5][][0])] | map({key: ., value: true}) | from_entries) as $warm
    | ($cold[0].frames) as $f
    | ([$f[0][5][][0]] | map({key: ., value: true}) | from_entries) as $first
    | ([$f | to_entries[] | select(any(.value[5][][0]; startswith("r") and ($first[.] | not) and $warm[.])) | .key] | first) as $hit
    | (($f[-1][1] - $f[0][1]) | fabs) as $travel
    | ((if $hit == null then $f[-1][1] else $f[$hit][1] end) - $f[0][1] | fabs) as $coldpt
    | if $travel == 0 then "not measured: the cold flick did not move the list"
      elif $coldpt < $least * $travel then "not measured: the cold flick reached rows drawn before after \($coldpt) of its \($travel) pt: it was not cold"
      else "cold for \($coldpt) of its \($travel) pt" end' 2> /dev/null)
  if [ -n "${cold:-}" ]; then
    echo "$cold"
    case $cold in "not measured"*) return 3 ;; esac
  elif [ -r "$1" ] && [ -r "$2" ] && [ -r "$3" ]; then
    echo "how cold the cold flick was could not be worked out"
    return 1
  fi
  for name in down up cold; do
    file=$1
    shift
    dir=-1
    [ "$name" = down ] && dir=1
    [ -r "$file" ] || { echo "not measured: no $name recording at '$file'"; return 3; }
    stats=$(flick_stats "$file" "$dir") || stats=""
    [ -n "$stats" ] || { echo "not measured: the $name recording could not be read"; return 3; }
    jq -r --arg n "$name" '"\($n): \(.frames) frames, \(.moved | . * 10 | round / 10) pt moved, \(.wheel) wheel events seen by the page; \(.posted)"' <<< "$stats"
    if [ "$(jq '.frames' <<< "$stats")" -lt 5 ]; then
      echo "not measured: the $name recording has under 5 frames"
      return 3
    fi
    moved[i]=$(jq '.moved' <<< "$stats")
    if awk -v m="${moved[i]}" -v d="$dir" -v min="$FLICK_MIN_PT" 'BEGIN { exit !(m * d < min) }'; then
      if awk -v m="${moved[i]}" -v d="$dir" -v min="$FLICK_MIN_PT" 'BEGIN { exit !(m * d <= -min) }'; then
        echo "$name: the list scrolled the other way (${moved[i]} pt)"
        red=1
      else
        echo "not measured: the $name flick moved the list ${moved[i]} pt, under $FLICK_MIN_PT: it did not land"
        return 3
      fi
    fi
    if [ "$(jq '.against != null' <<< "$stats")" = true ]; then
      jq -r --arg n "$name" '"\($n): the row in view moved \(.against.moved) pt against the flick at frame \(.against.i)"' <<< "$stats"
      red=1
    fi
    if [ "$(jq '.jumped != null' <<< "$stats")" = true ]; then
      jq -r --arg n "$name" '"\($n): the row in view moved \(.jumped.moved) pt where the list scrolled \(.jumped.scrolled) at frame \(.jumped.i): a correction of the scroll was lost"' <<< "$stats"
      red=1
    fi
    if [ "$(jq '.swapped != null' <<< "$stats")" = true ]; then
      jq -r --arg n "$name" '"\($n): no row in view at frame \(.swapped.i - 1) was still there at frame \(.swapped.i), where the list scrolled \(.swapped.by) pt"' <<< "$stats"
      red=1
    fi
    if [ "$(jq '.bad != null' <<< "$stats")" = true ]; then
      jq -r --arg n "$name" '"\($n): \(.badcount) frames with rows overlapping or a blank, first at frame \(.bad.frame): overlap \(.bad.over | join("; ")); gap \(.bad.gaps | join("; ")); edge uncovered \(.bad.edge)"' <<< "$stats"
      red=1
    fi
    i=$((i + 1))
  done
  if awk -v up="${moved[1]}" -v cold="${moved[2]}" -v share="$FLICK_MIN_SHARE" 'BEGIN { exit !(-cold < share * -up) }'; then
    echo "the flick over rows never drawn covered ${moved[2]} pt, under $FLICK_MIN_SHARE of the ${moved[1]} pt over measured rows: measuring them cut the momentum short"
    red=1
  fi
  return "$red"
}

# flick_top_verdict <recording> <the newest row's key>: a flick up that goes all the way to the list's start (#1273). Near
# the start the list puts its waiting height into the scroll while the flick runs; if that write
# ended the momentum, the flick stops short. Judged on where it ends: the scroll at 0, the first day
# heading and the newest row in their places, and nothing moving for FLICK_REST_MS. On the way there
# the rows stay whole and never move against the flick. From the first frame at the top on, only the
# end counts (the rubber band moves the rows). A step where the rows and the scroll part is said, not
# judged: a correction the list keeps looks like one it lost when it is as large as the flick's step.
FLICK_REST_MS=500
flick_top_verdict() {
  local way stats end red=0
  [ -r "${1:-}" ] || { echo "not measured: no recording at '${1:-}'"; return 3; }
  way="$1.way"
  jq -c '.frames |= (. as $f | ([range(0; $f | length) | select($f[.][1] <= 0)] | first) as $top | if $top == null then $f else $f[:$top] end)' "$1" > "$way" 2> /dev/null
  stats=$(flick_stats "$way" -1) || stats=""
  [ -n "$stats" ] || { echo "not measured: the recording could not be read"; return 3; }
  jq -r '"top: \(.frames) frames to the top, \(.moved | . * 10 | round / 10) pt moved, \(.wheel) wheel events seen by the page; \(.posted)"' <<< "$stats"
  if ! jq -e --argjson min "$FLICK_MIN_PT" '.frames >= 5 and .moved <= -$min' <<< "$stats" > /dev/null; then
    echo "not measured: the flick did not land, or began at the top"
    return 3
  fi
  if jq -e '.against != null' <<< "$stats" > /dev/null; then
    jq -r '"top: the row in view moved \(.against.moved) pt against the flick at frame \(.against.i)"' <<< "$stats"
    red=1
  fi
  if jq -e '.bad != null' <<< "$stats" > /dev/null; then
    jq -r '"top: \(.badcount) frames with rows overlapping or a blank, first at frame \(.bad.frame)"' <<< "$stats"
    red=1
  fi
  jq -r 'select(.jumped != null) | "top: said only: the row in view moved \(.jumped.moved) pt where the list scrolled \(.jumped.scrolled) at frame \(.jumped.i)"' <<< "$stats"
  end=$(jq -r --arg newest "${2:-}" --argjson rest "$FLICK_REST_MS" --argjson slack "$FLICK_SLACK_PT" '
    def near($a; $b): ($a - $b | fabs) <= $slack;
    .frames as $f | $f[-1] as $l | ($l[5] | sort_by(.[1])) as $e
    | [$f[] | select(.[0] >= $l[0] - $rest)] as $still
    | [ (if $l[1] != 0 then "the flick stopped \($l[1]) pt short of the top" else empty end),
        (if ($e | length) < 2 or ($e[0][0] | startswith("d") | not) or $e[1][0] != $newest or (near($e[0][1]; $l[3]) | not)
           then "the list does not begin with its first day at its own top and \($newest) under it (\($l[3])): \($e[:2] | map("\(.[0]) at \(.[1])") | join(", "))" else empty end),
        (if $l[0] - $f[0][0] < $rest or ([$still[] | [.[1], .[5]]] | unique | length) > 1
           then "the list was still moving in its last \($rest) ms" else empty end) ]
    | .[]' "$1" 2> /dev/null) || { echo "where the flick ended could not be worked out"; return 1; }
  # The last frame whole: the same rule as on the way.
  jq -c '.frames |= [.[-1], .[-1]]' "$1" > "$way" 2> /dev/null
  jq -e '.bad == null' <<< "$(flick_stats "$way" -1)" > /dev/null || end="${end:+$end
}rows overlapping or a blank at the end"
  if [ -n "$end" ]; then
    while IFS= read -r line; do echo "top: $line"; done <<< "$end"
    red=1
  fi
  return "$red"
}

# #1191 (spec 232 R-3c): a real trackpad flick over the calendar's hour grid, recorded once a frame
# as JSON {"posted": the helper's last line, "frames": [[ms, data-start, window top in hours], ...]},
# the window's top read from the first hour label's place. The window moves by the point (some
# frame between whole hours), never by a jump over FLICK_HOUR_JUMP of an hour between frames, and
# ends on a whole hour, the one `data-start` names. A flick that moved it under a tenth of an
# hour, or too few frames, is not measured.
FLICK_HOUR_JUMP=0.5
calendar_flick_verdict() { # <recording>
  [ -r "$1" ] || { echo "not measured: no recording at '$1'"; return 3; }
  local why status
  why=$(jq -r --argjson jump "$FLICK_HOUR_JUMP" '
    .frames as $f
    | ($f | length) as $n
    | if $n < 5 then "not measured: under 5 frames"
      else
        ([$f[] | .[2] - $f[0][2] | fabs] | max) as $far
        | ([$f[] | .[2] | . - floor | select(. > 0.05 and . < 0.95)] | length) as $between
        | ([range(1; $n) as $i | {i: $i, d: ($f[$i][2] - $f[$i - 1][2] | fabs)} | select(.d > $jump)] | first) as $hop
        | $f[-1] as $last
        | "\($n) frames, the window moved up to \($far * 100 | round / 100) h, \($between) frames between whole hours, ended at \($last[2]) with start \($last[1]); \(.posted)",
          (if $far < 0.1 then "not measured: the flick moved the window under a tenth of an hour"
           elif $between == 0 then "the window moved only in whole hours"
           elif $hop != null then "the window jumped \($hop.d * 100 | round / 100) h between frames at frame \($hop.i)"
           elif (($last[2] - ($last[2] | round)) | fabs) > 0.02 then "the window did not settle on a whole hour"
           elif ($last[2] | round) != $last[1] then "the window settled at \($last[2]) but its start says \($last[1])"
           else empty end)
      end' "$1" 2> /dev/null) || { echo "not measured: the recording could not be read"; return 3; }
  echo "$why"
  status=0
  if grep -q '^not measured' <<< "$why"; then status=3
  elif [ "$(wc -l <<< "$why")" -gt 1 ]; then status=1; fi
  return "$status"
}

# #1191, run 2f: the SQL that seeds a history store with 1,000 dictations of 30 to 120 words, the
# newest at <now ms> and each 17 minutes older, as crates/hyperme-platform/src/history.rs makes
# the table (the app adds the rest). Piped into sqlite3 by scripts/rig-live.sh.
history_seed_sql() { # <now ms>
  echo "CREATE TABLE dictations (id INTEGER PRIMARY KEY, started_ms INTEGER NOT NULL, finished_ms INTEGER, app TEXT, language TEXT, text TEXT, state TEXT NOT NULL CHECK (state IN ('recording', 'done', 'failed')), message TEXT, audio_bytes INTEGER NOT NULL DEFAULT 0);"
  echo "BEGIN;"
  # The quote comes in as a variable: macOS awk reads a hex escape greedily (its "x27en" is "~n").
  awk -v q="'" -v now="$1" 'BEGIN {
    split("send the weekly update to the team before lunch and mention the release moved to thursday", w, " ")
    for (i = 0; i < 1000; i++) {
      n = 30 + (i * 37) % 90; text = ""
      for (k = 0; k < n; k++) text = text (k ? " " : "") w[(i + k) % 16 + 1]
      at = now - i * 17 * 60000
      printf "INSERT INTO dictations VALUES (%d, %d, %d, %s, %s, %s, %s, NULL, 0);\n", 1000 - i, at, at + 4000, q "Notes" q, q "en" q, q text "." q, q "done" q
    }
  }'
  echo "COMMIT;"
}
