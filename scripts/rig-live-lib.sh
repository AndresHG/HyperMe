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
# within DRAG_HOP_BACK_MS (R-7). AC-6's drag goes through a hop, so a drag with none is red.
# Not here yet, for slice 6 to add before the check leaves rig/awaiting-checks.txt: R-19's other
# exception (while the panel shrinks, the offset is the one geometry gives for that frame; today a
# shrink that moves the nearest corner reads as a jump), and AC-6's one `placed` per hop with the
# new side, and Hyper's set_sheet_open side following it.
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
#   menu.jsonl        after ⇧↵: the ⋯ menu with its three items;
#   chose.jsonl       after ↓ ↓ ↓ ↵ in the menu: Not now hid the row;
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
  [ -r "$d/chose.jsonl" ] || { echo "no tree read after ↓ ↓ ↓ ↵ in the menu"; return 1; }
  if panel_has "$d/chose.jsonl" "row:$mail"; then echo "↓ ↓ ↓ ↵ in the menu did not hide $mail (Not now)"; return 1; fi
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
  echo "↓ selected $mail, ⇧↵ opened ⋯, ↓ ↓ ↓ ↵ chose Not now, ⌘Z undid it, a letter let the keys go, Esc closed only the menu, none reached the fixture; with nothing selected ⇧↵ reached it"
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

# --- Spec 1192, slice 0 (issue 1200): the pixel sampler checked against its own fixture ---------
# scripts/rig-pixels.sh runs rig/fixture/Capsule.swift (a PIXELS_W x PIXELS_H window) four ways and
# samples each with `rig-windows pixels` into its folder: inset.tsv (the capsule PIXELS_INSET from
# every edge), overflow.tsv (drawn past every edge), slide.tsv (half as wide, sliding right at
# PIXELS_SLIDE points a second until the right edge cuts it) and fallback.tsv (as inset, with
# --fallback). AC-3 and AC-5 of spec 1192 rest on this sampler, so it must see a cut where there is
# one, none where there is none, the content's box where it is, and every display frame.
PIXELS_W=240
PIXELS_H=64
PIXELS_INSET=6
PIXELS_SLIDE=60
PIXELS_MIN_FPS=30
# Two and a half frames at 60 a second: a longer gap in the slide is a frame the sampler missed.
PIXELS_MAX_GAP_MS=42
pixels_verdict() { # <folder>
  local d=$1 f
  for f in inset overflow slide fallback; do
    [ -r "$d/$f.tsv" ] || { echo "not measured: no samples at '$d/$f.tsv'"; return 3; }
  done
  # The captured display as the sampler named it, and its own refresh while the slide was
  # sampled (run 50878297073 could not tell a stalled display from a stalled stream).
  sed -n '1s/^# pixels .* \(display=[^"]*\)$/slide \1/p; 1s/^# pixels .* \(display=.*\) reason=.*$/slide \1/p' "$d/slide.tsv" | sed 's/ stopped=.*//'
  grep -h '^# vsync ' "$d/slide.tsv" | sed 's/^# /slide /'
  awk -F'\t' -v W="$PIXELS_W" -v H="$PIXELS_H" -v I="$PIXELS_INSET" -v S="$PIXELS_SLIDE" -v minfps="$PIXELS_MIN_FPS" -v maxgap="$PIXELS_MAX_GAP_MS" '
    function abs(v) { return v < 0 ? -v : v }
    function near(a, b, tol) { return a != "-" && abs(a - b) <= tol }
    FNR == 1 { c = FILENAME; sub(/.*\//, "", c); sub(/\.tsv$/, "", c) }
    /^# pixels / {
      m = $0; sub(/.* mode=/, "", m); sub(/ .*/, "", m); mode[c] = m
      if (m != "sck") { r = $0; sub(/.* reason=/, "", r); reason[c] = r }
      if ($0 ~ / stopped=/) { s = $0; sub(/.* stopped=/, "", s); stopped[c] = s }
      next
    }
    # The gap is measured over every line the stream sends, idle ones included: an idle frame is
    # the stream saying nothing changed, so only a stretch with no line at all is a missed frame.
    /^#/ { next }
    c == "slide" && $1 != "" {
      if (haveany && $1 - lastany > gap["slide"]) gap["slide"] = $1 - lastany
      lastany = $1; haveany = 1
    }
    $2 != "complete" || NF < 18 { next }
    {
      n[c]++
      if (c == "inset" && !("inset" in scale)) scale["inset"] = $9
      t = $1; cw = $7; ch = $8; bx = $10; by = $11; bw = $12; bh = $13; l = $14; rr = $15; tp = $16; bt = $17; cut = $18
      if (!(c in first)) first[c] = t
      last[c] = t
      if (!near(cw, W, 1) || !near(ch, H, 1)) size[c]++
      if (cut == 1) cuts[c]++
      if (c == "inset" || c == "fallback") {
        if (!near(bx, I, 1) || !near(by, I, 1) || !near(bw, W - 2 * I, 1.5) || !near(bh, H - 2 * I, 1.5)) box[c]++
      }
      if (c == "overflow" && !(l > 0 && rr > 0 && tp > 0 && bt > 0)) box[c]++
      if (c == "slide") {
        if (bx == "-") { box[c]++; next }
        if (!("slide" in x0)) { x0["slide"] = bx; firstcut = cut }
        if (havex && bx < lastx - 1) back++
        lastx = bx; havex = 1
        # A cut is the capsule reaching the right edge, and only that edge. The box and the cut
        # come from the same pixels: a cut box ends at the edge, an uncut one short of it.
        if ((cut == 1 && (bx + bw < cw - 0.05 || l > 0)) || (cut == 0 && bx + bw >= cw - 0.05)) wrongcut++
      }
    }
    END {
      split("inset overflow slide", sck, " ")
      for (i = 1; i <= 3; i++) if (mode[sck[i]] != "sck") { print sck[i] ": ScreenCaptureKit was not used: " (reason[sck[i]] == "" ? "no mode line" : reason[sck[i]]); bad = 1 }
      for (k in stopped) { print k ": the stream stopped early: " stopped[k]; bad = 1 }
      if (mode["fallback"] != "screencapture") { print "the forced fallback ran as \"" mode["fallback"] "\", not screencapture"; bad = 1 }
      if (n["inset"] < 1) { print "inset: no complete frame"; bad = 1 }
      if (cuts["inset"]) { print "inset: " cuts["inset"] " of " n["inset"] " frames cut, with the capsule " I " pt inside every edge"; bad = 1 }
      if (size["inset"]) { print "inset: " size["inset"] " of " n["inset"] " frames not " W "x" H " pt"; bad = 1 }
      if (box["inset"]) { print "inset: " box["inset"] " of " n["inset"] " frames with the box off " I "," I " " W - 2 * I "x" H - 2 * I; bad = 1 }
      if (n["overflow"] < 1) { print "overflow: no complete frame"; bad = 1 }
      if (cuts["overflow"] != n["overflow"]) { print "overflow: " n["overflow"] - cuts["overflow"] " of " n["overflow"] " frames not cut, with the capsule past every edge"; bad = 1 }
      if (box["overflow"]) { print "overflow: " box["overflow"] " frames without pixels on all four edges"; bad = 1 }
      span = (last["slide"] - first["slide"]) / 1000
      fps = span > 0 ? (n["slide"] - 1) / span : 0
      if (fps < minfps) { printf "slide: %d frames in %.2f s, %.1f a second, under %d\n", n["slide"], span, fps, minfps; bad = 1 }
      if (gap["slide"] > maxgap) { printf "slide: a gap of %.1f ms between frames, over %d: a frame was missed\n", gap["slide"], maxgap; bad = 1 }
      moved = lastx - x0["slide"]
      # At least a second of the slide: the box follows the capsule frame by frame.
      if (moved < S) { printf "slide: the box moved %.1f pt, under %d\n", moved, S; bad = 1 }
      if (back) { print "slide: the box went back in " back " frames"; bad = 1 }
      if (box["slide"]) { print "slide: " box["slide"] " frames with no box"; bad = 1 }
      if (firstcut == 1) { print "slide: cut from its first frame"; bad = 1 }
      if (!cuts["slide"]) { print "slide: never cut, though the capsule passed the right edge"; bad = 1 }
      if (wrongcut) { print "slide: " wrongcut " frames whose cut does not match the box at the right edge"; bad = 1 }
      if (n["fallback"] < 2) { print "fallback: " n["fallback"] + 0 " complete frames, under 2"; bad = 1 }
      if (cuts["fallback"] || box["fallback"]) { print "fallback: " cuts["fallback"] + 0 " frames cut and " box["fallback"] + 0 " with the box off"; bad = 1 }
      fspan = (last["fallback"] - first["fallback"]) / 1000
      ffps = fspan > 0 ? (n["fallback"] - 1) / fspan : 0
      # The units of contentRect are checked at this scale only (1.00 on a 1x display).
      sc = ("inset" in scale) ? scale["inset"] : "?"
      printf "scale %s: inset %d frames, overflow %d of %d cut, slide %d frames over %.2f s (%.1f a second, longest gap %.1f ms), box x %.1f to %.1f, %d cut; fallback %d frames (%.1f a second)\n", \
        sc, n["inset"], cuts["overflow"], n["overflow"], n["slide"], span, fps, gap["slide"], x0["slide"], lastx, cuts["slide"], n["fallback"], ffps
      exit bad + 0
    }' "$d/inset.tsv" "$d/overflow.tsv" "$d/slide.tsv" "$d/fallback.tsv"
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

# panel_click_outside_verdict <folder>: 5.5: a real click at the start of the fixture's field
# closes the panel, and the fixture is key with its caret there. Says each fault.
panel_click_outside_verdict() {
  local d=$1 bad=0
  [ -r "$d/opened.jsonl" ] || { echo "not measured: no tree of the panel at '$d' (no reader, or no Hyper to click)"; return 3; }
  if [ "$(cat "$d/gone" 2> /dev/null)" != yes ]; then echo "a click in the fixture's field left the panel on screen"; bad=1; fi
  if ! in_front "$d/after.state"; then echo "after the click the fixture is not key: $(cat "$d/after.state" 2> /dev/null)"; bad=1; fi
  if [ "$(state_of "$d/after.state" sel)" != 0,0 ]; then echo "the click did not reach the fixture's field (caret at $(state_of "$d/after.state" sel), not 0,0)"; bad=1; fi
  return "$bad"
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
# holds the point, as "<owner> (<pid>) layer <layer> '<title>'". Prints "none" when no window holds
# it, and "unknown" when the point is not two numbers (Hyper's centre can be a half point). A click on the wallpaper lands on the Dock's or Finder's desktop windows (red live nights of
# 21 December 2026: something clicked the wallpaper and macOS revealed the desktop).
window_at() {
  case "$2:$3" in *[!0-9.:-]* | :* | *:) echo unknown; return ;; esac
  [ -r "$1" ] || { echo none; return; }
  awk -F'\t' -v x="$2" -v y="$3" '$5 == 1 && x >= $6 && x < $6 + $8 && y >= $7 && y < $7 + $9 {
    printf "%s (%s) layer %s '"'"'%s'"'"'\n", $3, $2, $4, $10; found = 1; exit
  } END { if (!found) print "none" }' "$1" 2> /dev/null || echo none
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

# report_check <check> <verdict> [arguments...]: runs the verdict and reports the check from it.
# scripts/rig-live.sh reports every check through here, never with a bare `ok` (the verifier of PR
# 959: a verdict's wiring to its line had no offline test), and scripts/test-rig-live.sh holds both.
report_check() {
  local name=$1 why status=0
  shift
  why=$("$@") || status=$?
  report_measured "$name" "$status" "$why"
  # scripts/rig-live.sh notes the screen after each check (where the desktop prompt and the
  # fixture are); the offline tests define no such hook.
  if declare -F live_after_check > /dev/null; then live_after_check "$name"; fi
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
# windows, square, 64 to 128 points. Prints nothing, and fails, unless exactly one matches.
bubble_centre() {
  local found
  found=$(awk -F'\t' -v pid="$2" '$2 == pid && $5 == 1 && $4 > 0 && $8 == $9 && $8 >= 64 && $8 <= 128 { print $6 + $8 / 2, $7 + $9 / 2 }' "$1")
  [ -n "$found" ] && [ "$(echo "$found" | grep -c .)" -eq 1 ] || return 1
  echo "$found"
}

# AC-31: the window numbers to capture, from the same list: the bubble's (the rule above), and the
# pill's panel, which holds the pill and the cards (the app's one other window on screen above
# normal windows). Each prints nothing, and fails, unless exactly one window matches.
bubble_window() {
  local found
  found=$(awk -F'\t' -v pid="$2" '$2 == pid && $5 == 1 && $4 > 0 && $8 == $9 && $8 >= 64 && $8 <= 128 { print $1 }' "$1")
  [ -n "$found" ] && [ "$(echo "$found" | grep -c .)" -eq 1 ] || return 1
  echo "$found"
}
panel_window() {
  local found
  found=$(awk -F'\t' -v pid="$2" '$2 == pid && $5 == 1 && $4 > 0 && $8 != $9 { print $1 }' "$1")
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

# AC-31: the native look. <results> holds one line a window of LOOK_WINDOWS, `<name> <result>`, as
# rig-live.sh writes it from `swift scripts/rig-windows.swift compare <capture> <approved>`:
# `diff <differing pixels> <pixels>`, `size <capture WxH> <approved WxH>`, `no-capture` or
# `no-approved`. A window over LOOK_MAX_PERMILLE thousandths of changed pixels, or of another size,
# is red; a window with no capture, no approved image, or no readable result is not measured
# (status 3), never green. Says each window's result on stdout.
LOOK_WINDOWS="bubble pill card"
LOOK_MAX_PERMILLE=10
look_verdict() {
  local status=0 w line differing pixels
  for w in $LOOK_WINDOWS; do
    line=$(awk -v w="$w" '$1 == w { $1 = ""; sub(/^ /, ""); print; exit }' "$1" 2> /dev/null)
    case "$line" in
      "diff "*)
        read -r _ differing pixels <<< "$line"
        if ! is_count "$differing" || ! is_count "$pixels" || [ "$pixels" -eq 0 ]; then
          echo "$w: not measured: the comparison said '$line'"
          [ "$status" -eq 1 ] || status=3
        elif [ $((differing * 1000)) -gt $((pixels * LOOK_MAX_PERMILLE)) ]; then
          echo "$w: $differing of $pixels pixels changed, over $LOOK_MAX_PERMILLE in 1000"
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
# retry leaves out: a red soak gains nothing from a second try (review 2 of PR 962).
needs_retry() {
  local tap=$2 failures=0
  ! live_verdict "$1" "$3 $RETRY_LEAVES_OUT" > /dev/null 2>&1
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

# The checks the retry leaves out (design 9), each reported as not measured, never ok: a red soak
# on the first try stays red after merge_reports, since the retry's line is a skip.
# shellcheck disable=SC2034 # read by scripts/rig-live.sh
RETRY_LEAVES_OUT="soak idle budgets"
report_left_out() { report_measured "$1" 3 "not measured: not run on the retry (design 9)"; }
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
