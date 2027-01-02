#!/bin/bash
# Spec 671 AC-29, AC-30 (slice 8a, design 9): the live job. On a GitHub-hosted macOS runner, a
# rig build dictates into a fixture app in front while a helper posts real gestures at the
# bubble, and the fixture's own log says whether it kept the front and its selection.
#
#   bash scripts/rig-live.sh <rig build with the driver> <fixture> <gesture helper> <work folder> [--no-soak | --part <part> [--no-soak] | --only "<checks>" | --sense-starts | --busy-starts]
#
# The rig build is e2e.yml's (`--features rig,custom-protocol` with app/src-tauri/rig/
# tauri.rig.json as TAURI_CONFIG): the end-to-end driver is used only to read the pill's page
# (a sheet or a card shown); every action is either a scripted press of the scenario
# (app/src-tauri/src/rig.rs) or a real gesture from rig/fixture/Gesture.swift. The fixture is
# rig/fixture/Fixture.swift. The workflow (.github/workflows/live.yml) makes the virtual input
# (BlackHole) the default input and output before this script; this script plays a tone into it.
#
# Two runs of the app, each with its own scenario and folders; before each starts, the fixture is
# put in front and watched, so the app's start and the bubble appearing are watched moments:
#   1. 20 scripted dictations into the fixture's text field, then one into its secure field;
#      the bubble shown, a click on it (the quick sheet opens), Escape (it closes); the panel's
#      tabs clicked; on Dictations, ↓ ⌘↵ pastes the newest again and a double-click opens History
#      at it (spec 1049 AC-7);
#   2. one spoken question: an answer card shown, then Escape (it is dismissed);
#   2b. History with a correction open: a real click on the app's Dock tile keeps it, a minimised
#      Home comes back on the next, and a closed Home opens at its home page (#1028); Home, saved
#      at a place off the display, opens wholly on it (#1061);
#   2c. Automatic with a Commands model on a host of its own: a real press of the dictation key
#      does not warm that host, a real press of the command key warms it before its command
#      (spec 1037, R-9);
#   2i. a card that left the selected text out: a real ⇧↵ includes it (#1567);
#   2j. alerts, with the fixture in front: whose key ↵, Esc and the digits are, and a click on a
#      choice of Later or elsewhere (spec 1291); a real pointer on the Done card (#1361);
#   2k. a deep draft's question card: no key is its own until it is clicked (spec 507);
#   2l. Hyper as an agent (spec 922, AC-22): its card rises with the step it is on, grows with the
#      answer and goes with a real Escape, over the fixture; a real Escape while it reads the
#      calendar stops it (AC-18);
#   3. the soak (AC-8b-1): 30 scripted dictations a minute apart, the app's memory after the 5th
#      and the 30th, the crash files of the whole job; then idle (design 9) and the budget report
#      on the soak's own traces with --require key_down (design 4.1). Left out with --no-soak, the
#      one retry of a red night (design 9), whose soak, idle and budgets say "not measured".
# With --lock, only live::sleep_ends_a_meeting: it locks the screen for good, so live.yml runs it after
# everything else and adds its line to the night's. With --meeting-budgets, only live::meeting_budgets, by hand.
# With --part <desk|long>, only the checks under that heading of rig/live-checks.txt and the starts they stand on:
# live.yml gives each part a Mac of its own (design 9.3).
# With --only "<check> <check>…", only these and the starts they stand on (live_starts_of), without the soak.
# It says nothing of the others, so it is never the night's verdict.
# With --sense-starts, none of these: only live::call_sense_delays_no_dictation (spec 1291), which is on no
# list and runs when somebody asks for it. With --busy-starts, only live::busy_mac_loses_no_dictation
# (#1293), likewise.
# Windows captured on the way (AC-31): the bubble at rest, the pill saying "Not available in
# password fields", the answer card; each compared with its approved image in rig/look/.
# Writes <work>/live.tap for scripts/rig-ledger.sh (`# live`, one line per check of
# rig/live-checks.txt, `# exit N` last), so its checks are named `live::<check>`. Exits non-zero
# when any check is not ok or a listed check did not report exactly once (AC-29); a check on
# rig/awaiting-checks.txt was added red before the slice that makes it pass, and its own `not ok`
# is expected, its `ok` red, until that slice takes it off the list (live_verdict). The decisions
# are in scripts/rig-live-lib.sh, which scripts/test-rig-live.sh checks offline; the helpers
# (driver calls, waits, the report, `tally`) are the end-to-end run's, scripts/rig-e2e-lib.sh.
#
# Refuses to run anywhere but a GitHub-hosted macOS runner (AC-27, rig/probe/guard.sh); so do
# the rig build, the fixture and the gesture helper, each on its own.
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
rig_hosted_guard scripts/rig-live.sh

case "$# ${5:-}${7:+ $7}" in
  "4 " | "5 --no-soak" | "6 --part" | "7 --part --no-soak" | "5 --sense-starts" | "5 --busy-starts" | "5 --lock" | "5 --meeting-budgets" | "6 --only") ;;
  *)
    echo "usage: bash scripts/rig-live.sh <rig build with the driver> <fixture> <gesture helper> <work folder> [--no-soak | --part <part> [--no-soak] | --only \"<checks>\" | --sense-starts | --busy-starts | --lock | --meeting-budgets]" >&2
    exit 2
    ;;
esac
soak=1
case "${7:-${5:-}}" in --no-soak | --only) soak=0 ;; esac
sense_only=0
[ "${5:-}" = --sense-starts ] && sense_only=1
# #1630: --lock and --meeting-budgets, each one check of scripts/rig-live-meetings.sh and nothing else.
meeting_only=""
case "${5:-}" in --lock | --meeting-budgets) meeting_only=$5 ;; esac
busy_only=0
[ "${5:-}" = --busy-starts ] && busy_only=1
binary="$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")"
fixture=$2
gesture=$3
mkdir -p "$4"
work=$(cd "$4" && pwd -P)
# #820: an installed HyperMe reached by any path refuses to start.
export HYPERME_REQUIRE_TEST_COPY=1

port=$((20000 + RANDOM % 20000))
base="http://127.0.0.1:$port"
cleaned="Remind me to water the plants on Friday."
answer="A leap year has 366 days."
tap="$work/live.tap"
pid=""
session=""
# shellcheck source=scripts/rig-e2e-lib.sh
. "$root/scripts/rig-e2e-lib.sh"
# shellcheck source=scripts/rig-live-lib.sh
. "$root/scripts/rig-live-lib.sh"
# shellcheck source=scripts/sample-lib.sh
. "$root/scripts/sample-lib.sh"
# shellcheck source=scripts/rig-live-meetings.sh
. "$root/scripts/rig-live-meetings.sh"
echo "# live" > "$tap"
# Crash files are counted from here, for the whole job (AC-8b-1).
crash_mark="$work/crash-mark"
: > "$crash_mark"
mkdir -p "$work/look" "$work/run3"
# The window tool, compiled once: run as a script it compiles on each call (1.4 to 4.6 s), longer
# than the 2 s secure-field notice the pill's capture must catch (trials 8 to 10).
swiftc -O "$root/scripts/rig-windows.swift" -o "$work/rig-windows" 2> "$work/rig-windows-build.txt" \
  || say "#   scripts/rig-windows.swift did not compile; the window list and captures are not taken"
rw() { "$work/rig-windows" "$@"; }
rw list > "$work/order.tsv" 2> /dev/null
windows_in_order "$work/order.tsv" || say "#   the window list is not front to back: what is over what cannot be told (#1244)"
# Every real click, double-click and drag goes through `logged_gesture`: before and after it, the
# window under the point, the app in front, and whether macOS's "Click wallpaper to reveal desktop"
# window is up (clicks.tsv). After each check, the same for the screen (after-checks.tsv). On the
# night of 21 December 2026 something clicked the wallpaper; macOS revealed the desktop and every
# later panel check was red (Finder in front, the fixture pushed off screen). These name the click.
gesture_bin=$gesture
clicks="$work/clicks.tsv"
after_checks="$work/after-checks.tsv"
# #1221: the clicks since the app's last start that left the button down (name_stuck_click); each
# check of that start that is not green says so by that number.
stuck_clicks="$work/stuck-clicks.txt"
missed_clicks="$work/missed-clicks.txt"
: > "$missed_clicks"
: > "$stuck_clicks"
printf 'ms\tafter check\tgesture\tfront app\twindow at the start\twindow at the end\tprompt before\tprompt after\n' > "$clicks"
printf 'ms\tcheck\tfront app\tprompt\tfixture frame\n' > "$after_checks"
last_check=start
last_prompt=down
last_gesture="the start"
# shellcheck disable=SC2329 # called as "$gesture"
logged_gesture() {
  local status=0 out x y at end before after front
  case "${1:-}" in
    click | doubleclick | twice | drag | title | dock | minimise) ;;
    *)
      "$gesture_bin" "$@"
      return
      ;;
  esac
  rw list > "$work/gesture-before.tsv" 2> /dev/null
  before=$(desktop_prompt "$work/gesture-before.tsv")
  front=$(front_app)
  # title, dock and minimise find their own point and print it, as the callers read it.
  out=$("$gesture_bin" "$@" 2> "$work/gesture-said.txt") || status=$?
  # What the helper says about the button (#1221) goes to the report, the rest where it went.
  sed -n "s|^gesture: #1221: \(.*\)|#   #1221: \1: $*|p" "$work/gesture-said.txt" >> "$tap"
  cat "$work/gesture-said.txt" >&2
  name_stuck_click "$stuck_clicks" "$*"
  if [ "$status" -ne 0 ]; then missed_click "$* ended with $status: $(tail -1 "$work/gesture-said.txt")"; fi
  [ -n "$out" ] && printf '%s\n' "$out"
  case "$1" in
    title | dock | minimise) read -r x y <<< "$(printf '%s\n' "$out" | tail -1)" ;;
    *) x=${2:-} y=${3:-} ;;
  esac
  rw list > "$work/gesture-after.tsv" 2> /dev/null
  after=$(desktop_prompt "$work/gesture-after.tsv")
  at=$(window_at "$work/gesture-before.tsv" "${x:-}" "${y:-}")
  end=-
  [ "$1" = drag ] && end=$(window_at "$work/gesture-after.tsv" "$4" "$5")
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$(now_ms)" "$last_check" "$* -> ${x:-?} ${y:-?}" "$front" "$at" "$end" "$before" "$after" >> "$clicks"
  # To the report only: some callers keep this command's output as the point it clicked.
  if [ "$before" = down ] && [ "$after" = up ]; then
    echo "#   the desktop's 'Click wallpaper to reveal desktop' window came up with: $* (after $last_check; at the start over $at; at the end $end; $front in front)" >> "$tap"
  elif [ "$last_prompt" = down ] && [ "$before" = up ]; then
    # Up before this gesture, down after the last one: it came up late, or with no gesture.
    echo "#   the desktop's 'Click wallpaper to reveal desktop' window came up between: $last_gesture and $* (after $last_check)" >> "$tap"
  fi
  last_prompt=$after last_gesture=$*
  return "$status"
}
gesture=logged_gesture
live_after_check() {
  rw list > "$work/after-check.tsv" 2> /dev/null
  printf '%s\t%s\t%s\t%s\t%s\n' "$(now_ms)" "$1" "$(front_app)" "$(desktop_prompt "$work/after-check.tsv")" "$(fixture_frame "$work/after-check.tsv")" >> "$after_checks"
  last_check=$1
}
# #1107: the accessibility reader, compiled once, reads the native panel's tabs and their frames
# (panel_read, panel_point in scripts/rig-e2e-lib.sh), as the end to end job does.
if swiftc -O "$root/rig/probe/Reader.swift" -o "$work/reader" 2> "$work/reader-build.txt"; then
  export RIG_READER="$work/reader"
else
  say "#   rig/probe/Reader.swift did not compile; the panel's tabs are not read"
fi
# The responsible-process tool, compiled once likewise (scripts/sample-lib.sh reads it).
swiftc -O "$root/scripts/responsible-pid.swift" -o "$work/responsible-pid" 2> "$work/responsible-pid-build.txt" \
  || say "#   scripts/responsible-pid.swift did not compile; the app's helpers are not found"
export HM_RESPONSIBLE_PID="$work/responsible-pid"
look_results="$work/look/results.txt"
: > "$look_results"
checks="$root/rig/live-checks.txt"
if [ "${5:-}" = --only ]; then
  live_ask_only "$checks" "$work/only-checks.txt" "$6" || exit 2
  checks="$work/only-checks.txt"
  say "#   only these checks:${live_only% }"
fi
# A part with no soak counts the crash files itself, where the soak would have (AC-8b-1).
crash_line=0
if [ "${5:-}" = --part ]; then
  live_ask_part "$checks" "$6" "$work/part-checks.txt" "$work/part-awaiting.txt" || exit 2
  checks="$work/part-checks.txt"
  say "#   the part '$6': $(grep -c . "$checks") checks"
  if [ "$soak" = 1 ] && ! check_wanted soak; then soak=0 crash_line=1; fi
fi

# The first scripted press, the gap between presses, and the press into the secure field, in ms
# after the app wires its dictation: the fixture is in front well before the first, and the
# secure field has the focus well before the last.
first_ms=45000
gap_ms=6000
secure_ms=$((first_ms + gap_ms * (MIN_DICTATIONS - 1) + 35000))

flog="$work/fixture.log"
ctl="$work/fixture.ctl"
expect="$work/expect.txt"
: > "$expect"
fixture_pid=""
tone_pid=""
# The programs of the sensor's checks (spec 1291): the sensor alone, those that load it and the sampler.
watch_pid=""
sense_clients=""
sampler_pid=""
# The busy programs of a dictation on a busy Mac (#1293).
busy_pids=""
# And the one that hears the same tone beside HyperMe.
hear_pid=""
busy_deaf=""
# shellcheck disable=SC2329 # called by busy_start
busy_hush() {
  kill "$hear_pid" 2> /dev/null
  wait "$hear_pid" 2> /dev/null
  hear_pid=""
}
fx() { echo "$*" >> "$ctl"; }
# The selection of a state line already written, `loc,len`.
sel_of() { grep "^state $1 " "$flog" | tail -1 | sed -n 's/.* sel=\([^ ]*\).*/\1/p'; }
secure_of() { grep "^state $1 " "$flog" | tail -1 | sed -n 's/.* secure=\([0-9]*\).*/\1/p'; }
done_count() { # the scenario's done dictations with the cleaned text, or empty when unreadable
  sql "SELECT count(*) FROM dictations WHERE state = 'done' AND text = '$cleaned'"
}
# outcome_of_newest: the outcome of the newest done dictation's own trace, empty until the trace
# store (a thread of its own) has written it; the newest trace row can still be an older one's.
outcome_of_newest() {
  sql "SELECT outcome FROM trace WHERE kind = 'dictation' AND history_id = (SELECT max(id) FROM dictations WHERE state = 'done') ORDER BY id DESC LIMIT 1"
}
# shellcheck disable=SC2329 # called through until_n
newest_traced() { [ -n "$(outcome_of_newest)" ]; }
# The quick sheet: the web sheet in the pill's page, or (spec 1049, R-17a, the default)
# the app's window named "Quick panel" on screen, as the window server lists it.
# shellcheck disable=SC2329 # called by sheet_open
# native_panel_window <window list>: that window's number; empty when it is not on screen.
native_panel_window() { awk -F'\t' -v pid="$pid" '$2 == pid && $5 == 1 && $10 == "Quick panel" { print $1 }' "$1" 2> /dev/null | head -1; }
# shellcheck disable=SC2329 # called by sheet_open
native_panel_shown() { [ -n "$(rw list 2> /dev/null | awk -F'\t' -v pid="$pid" '$2 == pid && $5 == 1 && $10 == "Quick panel"')" ]; }
# native_panel_gone: a list was read; it is not on screen, and did not come or go as that was read.
native_panel_gone() {
  rw list > "$work/native-panel.tsv" 2> /dev/null
  [ -s "$work/native-panel.tsv" ] && [ -z "$(native_panel_window "$work/native-panel.tsv")" ] && ! untold "$work/native-panel.tsv" "$pid" "Quick panel"
}
# shellcheck disable=SC2329 # called through until_n
sheet_open() { [ "$(js pill "return !!document.getElementById('sheet')")" = true ] || native_panel_shown; }
# shellcheck disable=SC2329
sheet_closed() { [ "$(js pill "return !!document.getElementById('sheet')")" != true ] && native_panel_gone; }
# The answer card, by its answer: the morning card (spec 92) rises on its own in a fresh data
# folder and is another card (the second trial run, 11 December 2026).
# The answer as a JSON string literal, so any quote in it stays text in the page's script.
answer_js=$(jq -n --arg a "$answer" '$a')
# shellcheck disable=SC2329
card_shown() { [ "$(js pill "const c = document.getElementById('card'); return !!c && !c.hidden && c.innerText.includes($answer_js)")" = true ]; }
# Dismissed means no card at all: another card in the answer's place is not a dismissal.
# shellcheck disable=SC2329
card_gone() { [ "$(js pill "const c = document.getElementById('card'); return !c || c.hidden")" = true ]; }
# shellcheck disable=SC2329
notice_shown() { page_has pill "not available in password fields"; }

# look_capture <name> <window number> [<window width> <x,y,w,h>...]: the window's image, without its shadow, compared with its
# approved one, rig/look/<name>.png (AC-31). A window not found or not captured is `no-capture`.
# A capture of one or two colours is taken again, every half second for 3 s, since the page's text
# can be there before the window is drawn (trial 8's pill); still that flat, it is `flat`.
look_capture() {
  local png="$work/look/$1.png" i colours="" seen=""
  if [ -z "$2" ]; then
    echo "$1 no-capture" >> "$look_results"
    return 0
  fi
  for i in 1 2 3 4 5 6 7; do
    if screencapture -x -o -l "$2" "$png" 2> /dev/null && [ -s "$png" ]; then
      colours=$(rw colours "$png" 2> /dev/null)
      seen="$seen ${colours:-?}"
      if is_count "$colours" && [ "$colours" -gt 2 ]; then break; fi
    fi
    [ "$i" = 7 ] || sleep 0.5
  done
  if ! [ -s "$png" ]; then
    echo "$1 no-capture" >> "$look_results"
  elif ! is_count "$colours" || [ "$colours" -le 2 ]; then
    echo "$1 flat$seen" >> "$look_results"
  else
    echo "$1 $(rw compare "$png" "$root/rig/look/$1.png" "${@:3}" 2> /dev/null)" >> "$look_results"
  fi
}
# windows_now <name>: the window list at that capture, kept with the evidence.
windows_now() { rw list > "$work/look/windows-$1.tsv" 2> /dev/null; }
# The app's physical footprint with its WebKit helpers, in KiB; empty when the app's own cannot be
# read (scripts/sample-lib.sh). app_pids: the app and the helpers macOS holds it responsible for.
app_pids() {
  echo "$pid"
  hm_responsible_pids "$pid" || true
}
# app_kib <moment>: also keeps each reading in run3/memory.txt, with the evidence.
app_kib() {
  local p readings=""
  for p in $(app_pids); do readings="$readings$p $(hm_footprint_exact_kib "$p")
"; done
  printf '# %s\n%s' "$1" "$readings" >> "$work/run3/memory.txt"
  printf '%s' "$readings" | memory_total "$pid"
}
# The crash files of the job (scripts/rig-live-lib.sh, crash_files).
crash_count() { crash_files "$work" "$HOME/Library/Logs/DiagnosticReports" "$crash_mark"; }

finish() {
  stop
  [ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null
  [ -n "$tone_pid" ] && kill "$tone_pid" 2> /dev/null
  if [ "$crash_line" = 1 ]; then no_crash_files "$(crash_count)"; fi
  # Issue 1156: a run without the soak leaves the three checks it never ran out of its exit line.
  if [ "$soak" = 1 ]; then live_close "$checks" false; else live_close "$checks" true; fi
  if [ "$failures" -ne 0 ]; then
    echo "--- the app's output (last 40 lines) ---" >&2
    tail -40 "$work"/app*.out >&2
    exit 1
  fi
  exit 0
}
# What macOS was asked before run 2i changed it. A hosted Mac starts with Reduce motion on, and the
# approved pictures are of that: left off, the retry's Hyper moved (run 52349448283).
motion_was=""
# ask_motion <full|reduced>
ask_motion() {
  local reduce=false
  if [ "$1" = reduced ]; then reduce=true; fi
  defaults write com.apple.universalaccess reduceMotion -bool "$reduce" 2> "$work/motion.txt" \
    || say "#   run 2i: motion could not be set to $1: $(head -1 "$work/motion.txt")"
}
# Whatever ends the script, all it started ends with it, by pid.
# shellcheck disable=SC2329 # called by the trap
stop_all() {
  local p
  stop
  [ -n "$motion_was" ] && ask_motion "$motion_was"
  for p in $fixture_pid $tone_pid $watch_pid $sampler_pid $sense_clients ${live_call:-} ${live_voice:-} ${live_witness:-} $busy_pids $hear_pid; do kill "$p" 2> /dev/null; done
}
trap stop_all EXIT

# start_app <name> <scenario text>: starts the rig build with its scenario and the driver's
# session; fails when the driver did not answer in 60 s.
start_app() {
  if ! start_wanted "$1"; then
    say "#   the start '$1' is left out: only some checks were asked for"
    return 1
  fi
  : > "$stuck_clicks"
  forget_told_clicks
  # shellcheck disable=SC2034 # read by start_click
  app_started_ms=$(now_ms)
  echo "$2" > "$work/$1.toml"
  # HYPERME_DEV_KEYS=1: a test copy holds the card and sheet keys (Escape) only with it (#845);
  # this script runs only on a hosted runner, where no other HyperMe listens (review 2 of PR 959).
  # Spec 1049 R-17a: the quick panel users have, with nothing set; the web sheet, the way back, when
  # `native_panel` is 0 (run 2g).
  unset HYPERME_NATIVE_PANEL
  if [ "${native_panel:-1}" = 0 ]; then export HYPERME_NATIVE_PANEL=0; fi
  # #1630: the meetings with macOS's own streams start it in a bundle, and no other run does.
  if [ -n "$live_app" ]; then live_launch "$1" || return 1; else
    HYPERME_DEV_KEYS=1 HYPERME_RIG="$work/$1.toml" TAURI_WEBDRIVER_PORT=$port "$binary" > "$work/app-$1.out" 2>&1 &
    pid=$!
  fi
  # shellcheck disable=SC2329 # called through until_n
  ready() { wd GET /status | jq -e '.value.ready == true' > /dev/null 2>&1; }
  until_n 60 ready || return 1
  session=$(wd POST /session '{"capabilities":{}}' | jq -r '.value.sessionId // empty')
  [ -n "$session" ]
}
# fixture_under <x> <y>: the fixture's window is the one a click at that point lands on.
# shellcheck disable=SC2329 # called through until_n
fixture_under() {
  rw list > "$work/front-windows.tsv" 2> /dev/null
  case "$(window_at "$work/front-windows.tsv" "$1" "$2")" in *"'Rig live fixture'") return 0 ;; esac
  return 1
}
# The middle of the fixture's text field, "x y", from its ready line.
field_centre() {
  sed -n 's/^ready .* field=\([0-9-]*\),\([0-9-]*\),\([0-9]*\),\([0-9]*\).*/\1 \2 \3 \4/p' "$flog" | head -1 \
    | awk '{ print $1 + int($3 / 2), $2 + int($4 / 2) }'
}
# click_beside <file> <from>: a real click in a free part of the fixture's field, for a card that covers its
# middle: the first one from <from> points right of its left edge. "yes" in <file> only once it was made.
click_beside() {
  local x y w h at
  read -r x y w h < <(sed -n 's/^ready .* field=\([0-9-]*\),\([0-9-]*\),\([0-9]*\),\([0-9]*\).*/\1 \2 \3 \4/p' "$flog" | head -1)
  for ((at = x + $2; at < x + w; at += 20)); do
    if fixture_under "$at" "$((y + h / 2))"; then
      if "$gesture" click "$at" "$((y + h / 2))"; then echo yes; else echo "the click at $at failed"; fi > "$1"
      sleep 1
      return
    fi
  done
  echo "no part of the fixture's field is free" > "$1"
  missed_click "no part of the fixture's field is free from $2 points in; over its start is $(window_at "$work/front-windows.tsv" "$((x + $2))" "$((y + h / 2))")"
}
# fixture_state <folder> <name>: the fixture's state line, kept as <folder>/<name>.state.
fixture_state() {
  local tag="$2-$RANDOM"
  fx "state $tag"
  sleep 1
  grep "^state $tag " "$flog" | tail -1 > "$1/$2.state"
}

# front: a real click in the fixture's text field, so it is in front and key whatever the app's
# start did, then the caret at the end of its text.
front() {
  # shellcheck disable=SC2046 # two numbers
  set -- $(field_centre)
  # Its window over any other (Home fitted onto the runner's display covers the field, #1061), so
  # the click lands on the field; the click itself brings the fixture to the front.
  # The fixture reads its control file every 100 ms; the click's pointer move waits 300 ms before
  # the press (rig/fixture/Gesture.swift, leftClick), so the window is raised by then.
  fx "raise"
  # Only on the fixture's own window: a click on the wallpaper reveals the desktop, which pushes
  # every window off screen and turns each later check red (the live night of 21 December 2026:
  # on the retry the fixture's window was not on screen under its field, run 50796626271).
  if until_n 3 fixture_under "$1" "$2"; then
    "$gesture" click "$1" "$2"
  else
    # A card over the middle of the field (a Draft, an alert's choices): beside it.
    say "#   front: over the middle of the fixture's field is $(window_at "$work/front-windows.tsv" "$1" "$2"); the click goes beside it" >&2
    click_beside "$work/front-click.txt" 4
  fi
  sleep 1
  fx "focus text"
  last_front="front-$RANDOM"
  fx "state $last_front"
  sleep 1
  local len
  len=$(grep "^state $last_front " "$flog" | sed -n 's/.* text=\([0-9]*\).*/\1/p')
  fx "select ${len:-0} 0"
  sleep 0.5
  last_front="$last_front-set"
  fx "state $last_front"
  sleep 1
}

# --- The virtual input and its tone ------------------------------------------------------------

python3 - "$work/tone.wav" << 'PY'
import math, struct, sys, wave
with wave.open(sys.argv[1], "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(48000)
    w.writeframes(b"".join(struct.pack("<h", int(8000 * math.sin(2 * math.pi * 440 * i / 48000))) for i in range(48000 * 10)))
PY
# #1293: a tone with no seam for the whole run, since a seam would look like a hole.
[ "$busy_only" = 1 ] && python3 "$root/scripts/rig-tone.py" make "$work/tone.wav" 60
(while :; do afplay "$work/tone.wav" || exit; done) &
tone_pid=$!
if [ "$busy_only" = 1 ]; then
  # The player goes before the busy programs, or a hole could be the tone's own.
  sleep 1
  sudo -n renice -n -20 -p "$(pgrep -P "$tone_pid" afplay)" > /dev/null 2>&1 || say "#   the tone's player keeps its ordinary priority"
fi
input=$(SwitchAudioSource -c -t input 2> /dev/null)
output=$(SwitchAudioSource -c -t output 2> /dev/null)
playing=0
kill -0 "$tone_pid" 2> /dev/null && playing=1
report_check virtual_input input_verdict "$input" "$output" "$playing"

# The program that takes the microphone, plays silence or only waits, for the sensor's checks (spec 1291).
swiftc -O "$root/rig/fixture/CallApp.swift" -o "$work/call-app" 2> "$work/call-app-build.txt" \
  || say "#   rig/fixture/CallApp.swift did not compile; no call is made"
# shellcheck disable=SC2329 # called through until_n
fixture_ready() { grep -q '^ready ' "$flog" 2> /dev/null; }
# start_fixture: the fixture started; fails when it is not ready in 20 s.
start_fixture() {
  "$fixture" "$flog" "$ctl" > "$work/fixture.out" 2>&1 &
  fixture_pid=$!
  until_n 20 fixture_ready
}

# --- A dictation's start beside the sensor (spec 1291), a run by hand ------------------------------

# With --sense-starts, this and nothing else. The app is started 16 times, by turns with the scripted
# sensor and the Mac's own, each time with the same 6 dictations: the first after a launch, and 5
# more. Meanwhile 25 silent programs are in macOS's list of sound processes, since the sensor reads each
# one, and 3 more start and stop sound five times a second each, on both sides alike: the sensor hears of
# each change, so it reads again and again while the microphone opens. That is its worst, not a usual
# day. Its own thread is watched, to know when it read; without it the app's main thread is, at the
# same pace, so that watching costs both sides the same. A start that has not the sensor asked for,
# or whose sensor cannot read, gives no row; up to 4 more make up for those.
SENSE_DICTATIONS=6
# shellcheck disable=SC2329 # called through until_n
sense_traced() { [ "$(sql "SELECT count(*) FROM span WHERE name = 'mic_start'")" -ge "$SENSE_DICTATIONS" ] 2> /dev/null; }
# sense_launches <with|without>: how many starts of that kind gave their rows.
sense_launches() { grep -c "^$1$(printf '\t')[0-9]*$(printf '\t')first" "$sense_starts"; }
# sense_start <n> <with|without>: one start of the app, its rows added to $sense_starts.
# shellcheck disable=SC2329 # called through by_turns
sense_start() {
  local n=$1 sense=$2 real=false thread=--main samples="$work/sense-$1-thread.tsv" starts="$work/sense-$1-starts.tsv"
  if [ "$sense" = with ]; then real=true thread=call-sense; fi
  front
  data_dir="$work/sense-$n/data"
  if ! start_app "sense-$n" "data_dir = \"$data_dir\"
logs_dir = \"$work/sense-$n/logs\"
real_call_sense = $real
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
$sense_keys"; then
    say "#   start $n, $sense the sensor: the rig build's driver did not answer in 60 s"
    stop
    return
  fi
  python3 "$root/scripts/rig-thread-time.py" "$pid" "$thread" > "$samples" 2> "$work/sense-$n-thread.txt" &
  sampler_pid=$!
  until_n 90 sense_traced || say "#   start $n, $sense the sensor: fewer than $SENSE_DICTATIONS dictations traced"
  # The same measure as the budget report's key-down: the length of `mic_start`.
  sql "SELECT s.duration_us || char(9) || t.started_ms FROM span s JOIN trace t ON t.id = s.trace_id WHERE s.name = 'mic_start' AND t.kind = 'dictation' AND coalesce(json_extract(s.fields, '\$.no_audio'), 0) = 0 ORDER BY t.started_ms" > "$starts"
  if ! rig_get /rig/call/sensor | jq -e --argjson r "$real" '.real == $r and .reads' > /dev/null 2>&1; then
    say "#   start $n: the app did not have a working sensor as asked ($sense the Mac's own); left out"
  elif [ "$(grep -c . "$starts")" != "$SENSE_DICTATIONS" ]; then
    say "#   start $n, $sense the sensor: not $SENSE_DICTATIONS dictations with sound; left out"
  else
    sense_reads "$samples" "$starts" \
      | awk -v s="$sense" -v n="$n" '{ print s "\t" n "\t" (NR == 1 ? "first" : "later") "\t" $0 }' >> "$sense_starts"
  fi
  kill "$sampler_pid" 2> /dev/null
  wait "$sampler_pid" 2> /dev/null
  sampler_pid=""
  stop
}
# by_turns <function>: calls it with <n> <with|without> for 16 starts of the app, by turns, and for up to 4
# more when some gave no row.
by_turns() {
  local n=0 kind
  for kind in without with with without without with with without without with with without without with with without; do
    n=$((n + 1))
    "$1" "$n" "$kind"
  done
  for n in 17 18 19 20; do
    for kind in without with; do
      if [ "$(sense_launches "$kind")" -lt "$SENSE_LAUNCHES" ]; then
        "$1" "$n" "$kind"
        break
      fi
    done
  done
}
if [ "$sense_only" = 1 ]; then
  sense_starts="$work/sense-starts.tsv"
  : > "$sense_starts"
  sense_listed=""
  sense_keys=""
  for i in $(seq 0 $((SENSE_DICTATIONS - 1))); do
    sense_keys="$sense_keys
[[keys]]
at_ms = $((20000 + 4000 * i))
hold_ms = 1000"
  done
  if [ -x "$work/call-app" ] && start_fixture; then
    for i in $(seq 1 25); do
      "$work/call-app" "$work/sound-client.$i" client 3600 2> /dev/null &
      sense_clients="$sense_clients $!"
    done
    for i in 1 2 3; do
      "$work/call-app" "$work/quick-sound.$i" sound 3600 2>> "$work/quick-sound.txt" &
      sense_clients="$sense_clients $!"
    done
    sleep 10
    sense_listed=$(cat "$work"/sound-client.* | sed -n 's/^processes \([0-9]*\).*/\1/p' | sort -n | tail -1)
    by_turns sense_start
  else
    say "#   no call app or no fixture; the app is not started"
  fi
  report_check call_sense_delays_no_dictation sense_starts_verdict "$sense_starts" "$sense_listed"
  # Only a plain `ok`: not measured is not green here either.
  grep -qx "ok call_sense_delays_no_dictation" "$tap"
  exit
fi

# How long the app is left after its driver answers, before the first click (#1221, below).
SETTLED_S=20

# --- One check of a meeting with real streams, on its own (#1630) -------------------------------------

if [ -n "$meeting_only" ]; then
  start_fixture || say "#   the fixture did not start"
  if [ "$meeting_only" = --lock ]; then
    only=sleep_ends_a_meeting
    meeting_ends_at_a_lock
    report_check sleep_ends_a_meeting lock_ends_verdict "$work/real-lock"
  else
    only=meeting_budgets
    meeting_within_budgets
    report_check meeting_budgets meeting_budgets_verdict "$work/real-budgets"
  fi
  [ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null
  [ -n "$tone_pid" ] && kill "$tone_pid" 2> /dev/null
  # Only a plain `ok`: not measured is not green here either.
  grep -qx "ok $only" "$tap"
  exit
fi

# --- A dictation begun on a busy Mac (#1293), a run by hand --------------------------------------

# With --busy-starts, this and nothing else. Live text, opened late in a call, uses almost three cores
# until it has caught up. A hosted Mac has no Apple recognizer, so three programs that only count stand in
# for it, on a Mac with three cores: harder than the owner's, with more, and not the same, since they
# touch no sound. The app is started 16 times, by turns with and without them, each time with the same 6
# dictations. Its own sounds and its muting are off: both would be in the tone that says whether a
# recording is whole. Another program, `call-app hear`, records the same tone all along, on both sides alike:
# a hole that it has too is the tone's.
# busy_used: the hundredths of a second of processor the busy programs have used.
# shellcheck disable=SC2329 # called by busy_start
busy_used() {
  # shellcheck disable=SC2086 # one argument per pid
  ps -o time= -p "$(echo $busy_pids | tr ' ' ',')" 2> /dev/null \
    | awk -F: '{ s = 0; for (i = 1; i <= NF; i++) s = s * 60 + $i; t += s } END { printf "%d\n", t * 100 }'
}
# shellcheck disable=SC2329 # called through until_n
busy_done() { [ "$(sql "SELECT count(*) FROM dictations WHERE state = 'done'")" = "$SENSE_DICTATIONS" ]; }
# busy_scenario <n>: the scenario's folders and words.
busy_scenario() {
  echo "data_dir = \"$work/busy-$1/data\"
logs_dir = \"$work/busy-$1/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\""
}
# busy_start <n> <with|without>: one start of the app, its rows added to $sense_starts.
# shellcheck disable=SC2329 # called through by_turns
busy_start() {
  local n=$1 kind=$2 p from=0 used=0 cores=0 id held start whole whose rows="$work/busy-$1.tsv" heard="$work/busy-$1-heard.tsv"
  # What is lost or cannot be read once ends the run: 16 starts more would say nothing else.
  if [ -n "$busy_deaf" ] || busy_over "$sense_starts"; then return; fi
  : > "$heard"
  front
  data_dir="$work/busy-$n/data"
  mkdir -p "$data_dir"
  cp "$work/busy-config.toml" "$data_dir/config.toml"
  "$work/call-app" "$work/heard-$n.tsv" hear 3600 2>> "$work/busy-tone.txt" &
  hear_pid=$!
  sudo -n renice -n -20 -p "$hear_pid" > /dev/null 2>&1
  # Without it nobody can say whose a hole is: the run ends here, before it has cost its 15 minutes.
  if ! until_n 20 grep -q '^hearing ' "$work/heard-$n.tsv"; then
    say "#   start $n: the program that hears the tone beside HyperMe did not begin: $(tail -1 "$work/busy-tone.txt" 2> /dev/null)"
    busy_deaf=1
    busy_hush
    return
  fi
  if ! start_app "busy-$n" "$(busy_scenario "$n")$busy_keys"; then
    say "#   start $n, $kind the busy programs: the rig build's driver did not answer in 60 s"
    stop
    busy_hush
    return
  fi
  if [ "$kind" = with ]; then
    for p in 1 2 3; do
      yes > /dev/null &
      busy_pids="$busy_pids $!"
    done
    from=$(now_ms)
  fi
  until_n 90 sense_traced
  until_n 20 busy_done || say "#   start $n, $kind the busy programs: not $SENSE_DICTATIONS dictations done"
  if [ "$kind" = with ]; then
    used=$(busy_used)
    cores=$((${used:-0} * 1000 / ($(now_ms) - from)))
    for p in $busy_pids; do kill "$p" 2> /dev/null; wait "$p" 2> /dev/null; done
    busy_pids=""
  fi
  # What is heard comes in pieces of about a tenth of a second, and a little after the last recording is needed.
  sleep 1
  kill -0 "$hear_pid" 2> /dev/null || say "#   start $n: the program that hears the tone had ended by itself"
  busy_hush
  say "#   start $n, $kind: $(grep -c 'buffer underrun or overrun' "$work/app-busy-$n.out") overruns told to HyperMe, $(grep -c '^lost ' "$work/heard-$n.tsv") pieces lost by the other program"
  busy_rows > "$rows"
  while read -r id start held; do
    whole=$(python3 "$root/scripts/rig-tone.py" read "$data_dir/history/audio/$id.wav" 2>> "$work/busy-tone.txt") || continue
    whose=-
    [ "$(cut -f4 <<< "$whole")" = 0 ] || whose=$(busy_whose "$n" "$id")
    printf '%s\t%s\t%s\t%s\n' "$start" "$held" "$whole" "$whose" >> "$heard"
    # A recording with a hole or no tone is kept, to hear whether the tone itself had stopped. It holds only that.
    case "$(cut -f2,4 <<< "$whole" | tr '\t' ' ')" in "1 0") ;; *) cp "$data_dir/history/audio/$id.wav" "$work/busy-$n-$id.wav" ;; esac
  done < "$rows"
  stop
  busy_join "$kind" "$n" "$cores" "$SENSE_DICTATIONS" < "$heard" >> "$sense_starts"
}
if [ "$busy_only" = 1 ]; then
  sense_starts="$work/busy-starts.tsv"
  : > "$sense_starts"
  busy_keys=""
  for i in $(seq 0 $((SENSE_DICTATIONS - 1))); do
    busy_keys="$busy_keys
[[keys]]
at_ms = $((20000 + 5000 * i))
hold_ms = 2000"
  done
  # The rig writes its first config with its stand-ins, and keeps one that is there: made once, then changed.
  data_dir="$work/busy-0/data"
  if start_fixture && start_app busy-0 "$(busy_scenario 0)
[[keys]]
at_ms = 3600000
hold_ms = 1000"; then
    stop
    sed -e 's/^sounds = true$/sounds = false/' -e 's/^mute_while_dictating = true$/mute_while_dictating = false/' \
      "$data_dir/config.toml" > "$work/busy-config.toml"
    if grep -qx 'sounds = false' "$work/busy-config.toml" && grep -qx 'mute_while_dictating = false' "$work/busy-config.toml"; then
      by_turns busy_start
    else
      say "#   the app's sounds or its muting could not be turned off; nothing was measured"
    fi
  else
    stop
    say "#   no fixture or no first start of the app; nothing was measured"
  fi
  report_check busy_mac_loses_no_dictation busy_starts_verdict "$sense_starts"
  grep -qx "ok busy_mac_loses_no_dictation" "$tap"
  exit
fi

# --- The key filter (#1559) ----------------------------------------------------------------------

# HyperMe's own filter without the app, before the fixture is there: nothing here needs the front.
key_filter="$work/key-filter.tsv"
if check_wanted closing_keys_lose_no_click; then
  if swiftc -O "$root/rig/fixture/KeyFilter.swift" -o "$work/key-filter" 2> "$work/key-filter-build.txt"; then
    "$work/key-filter" "$key_filter" 2 "$(dirname "$binary")/examples/card_keys_hold" 2>> "$tap" \
      || say "#   the key filter helper ended early"
  else
    say "#   rig/fixture/KeyFilter.swift did not compile; the key filter is not checked"
  fi
fi
report_check closing_keys_lose_no_click key_filter_verdict "$key_filter"

# --- A call is noticed (spec 1291 AC-33) ----------------------------------------------------------

# The app's own sensor in a program of its own (the rig build's is scripted), before any HyperMe
# runs, and a small program that takes the microphone.
call_watch="$work/call-watch.tsv"
call_rest=""
call_busy=""
call_heard=0
call_kib=""
call_lines() { wc -l < "$call_watch" 2> /dev/null | tr -d ' '; }
if check_wanted call_is_noticed && [ -x "$work/call-app" ]; then
  "$(dirname "$binary")/examples/call_watch" 15 > "$call_watch" 2> "$work/call-watch.txt" &
  watch_pid=$!
  # Its footprint before the sensor has a reader, after the rest and after the sounds.
  sleep 8
  call_kib=$(hm_footprint_exact_kib "$watch_pid")
  sleep 12
  cpu_before=$(hm_cpu_seconds "$watch_pid")
  sleep 30
  cpu_after=$(hm_cpu_seconds "$watch_pid")
  call_rest=$(idle_cpu_pct "$cpu_before" "$cpu_after" 30)
  call_kib="$call_kib $(hm_footprint_exact_kib "$watch_pid")"
  cpu_after=$(hm_cpu_seconds "$watch_pid")
  call_heard=$(call_lines)
  "$work/call-app" "$work/call-sound.tsv" sound 30 2>> "$tap" || say "#   the call app's sounds ended early"
  call_busy=$(idle_cpu_pct "$cpu_after" "$(hm_cpu_seconds "$watch_pid")" 30)
  call_heard=$(($(call_lines) - call_heard))
  call_kib="$call_kib $(hm_footprint_exact_kib "$watch_pid")"
  "$work/call-app" "$work/call-app.tsv" mic 35 2>> "$tap" || say "#   the call app's microphone ended early"
  kill "$watch_pid" 2> /dev/null
  wait "$watch_pid" 2> /dev/null
  watch_pid=""
fi
report_check call_is_noticed call_noticed_verdict "$work/call-app.tsv" "$call_watch"
report_check call_sense_at_rest call_rest_verdict "$call_rest" "$call_busy" "$call_heard" "$call_kib"

# --- Run 1: dictations, the secure field, the bubble and the quick sheet ----------------------

# #1221: in the first seconds of a start macOS can handle a click's release up to 661 ms late (run
# 51431033257), and refused it when the gesture helper had ended by then: the button stayed down. The
# helper now stays until the button is let go. None of the 106 clicks made 20 s or more after a
# start stuck even before that. A check about something else still waits this long after its start
# before its first real click, until nights with the new helper say it can go.
keys=""
for i in $(seq 0 $((MIN_DICTATIONS - 1))); do
  keys="$keys
[[keys]]
at_ms = $((first_ms + gap_ms * i))
hold_ms = 1600"
done
clip_before="rig-live clipboard $RANDOM$RANDOM"
printf '%s' "$clip_before" | pbcopy

# The fixture first, in front and watched before the app starts, so the bubble appearing is one
# of the watched moments (review 2 of PR 959).
if ! start_fixture; then
  for t in dictations_traced focus_stays paste_lands secure_field_is_silent; do
    not_ok "$t" "not run: the fixture app did not start in 20 s"
  done
  finish
fi
fixture_pid_logged=$(sed -n 's/^ready pid=\([0-9]*\).*/\1/p' "$flog" | head -1)
front
# Evidence, not a verdict: whether the gesture helper's Escape reaches the app in front with no
# HyperMe running, posted at the HID level and at the session level (trial 4: a card never took
# it, and the fixture never got it).
for at in hid session; do
  before=$(grep -c '^keydown code=53$' "$flog")
  "$gesture" key escape "$at"
  sleep 1
  say "#   the helper's Escape at the $at level reached the fixture: $(($(grep -c '^keydown code=53$' "$flog") - before)) times"
done
held=$(sel_of "$last_front")
fx "mark watch"

if ! start_app run1 "data_dir = \"$work/data\"
logs_dir = \"$work/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
$keys
[[keys]]
at_ms = $secure_ms
hold_ms = 1600"; then
  for t in dictations_traced focus_stays paste_lands secure_field_is_silent; do
    not_ok "$t" "not run: the rig build's driver did not answer in 60 s"
  done
  finish
fi
# The presses count from when the app wires its dictation, before its driver answers: deadlines
# counted from now are later than the presses, never earlier.
started=$(date +%s)
# shellcheck disable=SC2329 # called through until_n
bubble_up() {
  rw list > "$work/windows.tsv" 2> /dev/null
  bubble_centre "$work/windows.tsv" "$pid" > /dev/null
}
# click_hyper <run>: a real click on Hyper where it is now (#1221). It waits up to about 10 s for
# two window lists 0.5 s apart to find Hyper at the same place (bubble_still), clicks there, and
# says when Hyper is not where it was last found (hyper_at), or not at rest. Each click's two lists
# and the list after it are kept in hyper-clicks/ (<n>-rest, <n>-later, <n>-after), so a click that
# hits Hyper and opens nothing can be read afterwards.
hyper_at=""
hyper_clicks=0
# shellcheck disable=SC2329 # called through until_n
hyper_rests() {
  rw list > "$work/windows.tsv" 2> /dev/null
  sleep 0.5
  rw list > "$work/windows-later.tsv" 2> /dev/null
  rest=$(bubble_still "$work/windows.tsv" "$work/windows-later.tsv" "$pid")
}
click_hyper() {
  local rest="" kept="$work/hyper-clicks"
  hyper_clicks=$((hyper_clicks + 1))
  mkdir -p "$kept"
  if ! until_n 5 hyper_rests; then
    cp "$work/windows-later.tsv" "$kept/$hyper_clicks-later.tsv" 2> /dev/null
    missed_click "$1: Hyper not at rest on screen in about 10 s (no single bubble, or it kept moving; hyper-clicks/$hyper_clicks-later.tsv)"
    return 1
  fi
  cp "$work/windows.tsv" "$kept/$hyper_clicks-rest.tsv" 2> /dev/null
  cp "$work/windows-later.tsv" "$kept/$hyper_clicks-later.tsv" 2> /dev/null
  if [ -n "$hyper_at" ] && [ "$rest" != "$hyper_at" ]; then
    say "#   $1: Hyper moved from $hyper_at to $rest since it was last found (#1221)"
  fi
  hyper_at=$rest
  # shellcheck disable=SC2086 # Hyper's "x y"
  "$gesture" click $hyper_at
  rw list > "$kept/$hyper_clicks-after.tsv" 2> /dev/null
}
if until_n 30 bubble_up; then
  bubble=$(bubble_centre "$work/windows.tsv" "$pid")
  moment bubble_shown "$held"
  sleep 2
  look_capture bubble "$(bubble_window "$work/windows.tsv" "$pid")"
else
  echo "bubble_shown -" >> "$expect"
  say "#   no bubble window of the app on screen in 30 s"
fi

seen=0
for n in $(seq 1 "$MIN_DICTATIONS"); do
  deadline=$((started + (first_ms + gap_ms * (n - 1)) / 1000 + 40))
  got=""
  while [ "$(date +%s)" -le "$deadline" ]; do
    got=$(done_count)
    if is_count "$got" && [ "$got" -ge "$n" ]; then break; fi
    sleep 0.5
  done
  if is_count "$got" && [ "$got" -ge "$n" ]; then
    seen=$got
    moment "dictation-$n" -
  else
    echo "dictation-$n -" >> "$expect"
    say "#   dictation $n not in the history by its deadline"
  fi
done

# The press into the secure field: the pill says "Not available in password fields". Before and
# after count every row and trace, so a recording started and then cancelled or failed is seen.
before=$(recorded_count)
fx "focus secure"
notice=0
deadline=$((started + secure_ms / 1000 + 40))
while [ "$(date +%s)" -le "$deadline" ]; do
  if notice_shown; then
    notice=1
    windows_now pill
    look_capture pill "$(panel_window "$work/look/windows-pill.tsv" "$pid")"
    break
  fi
  sleep 0.3
done
sleep 3
fx "state secure"
sleep 1
after=$(recorded_count)
report_check secure_field_is_silent secure_verdict "$notice" "$(secure_of secure)" "$before" "$after"

# The bubble: a real click on it opens the quick sheet; Escape closes it. The fixture keeps the
# front and its selection throughout.
fx "focus text"
fx "state pre-gestures"
sleep 1
held=$(sel_of pre-gestures)
if [ -n "${bubble:-}" ]; then
  # shellcheck disable=SC2086 # two numbers
  "$gesture" click $bubble
  sleep 1
  moment click "$held"
  if until_n 10 sheet_open; then
    moment sheet_open "$held"
    # Evidence, not a verdict: the sheet's words, with its hint when it holds no keys.
    js pill "return document.getElementById('sheet').innerText" > "$work/sheet.txt" 2>&1 || true
  else echo "sheet_open $held" >> "$expect"; say "#   no quick sheet 10 s after the click"; fi
  "$gesture" key escape hid
  if until_n 10 sheet_closed; then moment sheet_closed "$held"; else
    echo "sheet_closed $held" >> "$expect"
    say "#   the quick sheet still open 10 s after Escape"
    # Evidence, not a verdict: the same key at the session level.
    "$gesture" key escape session
    if until_n 5 sheet_closed; then say "#   an Escape at the session level closed it"; else say "#   an Escape at the session level did not close it either"; fi
  fi
else
  printf 'click %s\nsheet_open %s\nsheet_closed %s\n' "$held" "$held" "$held" >> "$expect"
fi

fx "value $work/value.txt"
# Past the 2 s until the clipboard is put back after the last paste (#1390).
sleep 3
clip_after=$(pbpaste 2> /dev/null)
report_check paste_lands paste_verdict "$work/value.txt" "$cleaned" "$seen" "$clip_before" "$clip_after"

# Evidence, not a verdict: how each dictation ended (pasted or only copied), for a paste that
# never lands.
sql "SELECT outcome, count(*) FROM trace GROUP BY outcome" > "$work/outcomes.txt" 2>&1 || true

traced=$(sql "SELECT count(DISTINCT d.id) FROM trace t JOIN dictations d ON d.id = t.history_id WHERE d.state = 'done' AND d.text = '$cleaned'")
report_check dictations_traced traced_verdict "$traced"
fx "mark unwatch"

# #1107 (spec 1049 slice 3): a real click on Hyper opens the panel; a real click at the centre of
# the Chat tab's frame, then of To do's, as the accessibility reader finds them, each switches the
# tab shown, through Swift's own event path (the rig's /rig/panel/<kind> goes around it); Escape
# closes the panel. The trees are kept as evidence (tab-click/).
tabs="$work/tab-click"
if [ -n "${bubble:-}" ] && [ -n "${RIG_READER:-}" ]; then
  mkdir -p "$tabs" "$work/panel"
  # shellcheck disable=SC2086 # the bubble's "x y"
  "$gesture" click $bubble
  until_n 10 panel_read || say "#   no window titled $PANEL_TITLE 10 s after a click on Hyper"
  cp "$work/panel/tree.jsonl" "$tabs/opened.jsonl" 2> /dev/null
  for tab in chat todo; do
    if at=$(panel_point "$work/panel/tree.jsonl" "tab:$tab"); then
      # shellcheck disable=SC2086 # the tab's "x y"
      "$gesture" click $at
      sleep 1
    else
      missed_click "no point for the tab $tab"
    fi
    panel_read
    cp "$work/panel/tree.jsonl" "$tabs/$tab.jsonl" 2> /dev/null
  done
  "$gesture" key escape hid
  until_n 5 panel_gone || say "#   the panel still on screen 5 s after Escape"
fi
report_check panel_tab_click tab_click_verdict "$tabs"

# Spec 1049 AC-7 (slice 4): Dictations' keys and double-click as a hand uses them, on run 1's own
# scripted dictations (the newest is the last of its 20 presses; the secure field's recorded
# nothing). Paste again: the fixture in front with its field emptied; a real click on Hyper, a real
# click on the Dictations tab at its frame, a real ↓ (the newest) and a real ⌘↵; the fixture's
# field then holds that dictation's text alone. Double-click: a real one on the newest row puts
# its text on the clipboard and opens Home at History's item (#history/<id>), and the panel
# closes. The clipboard is put back, and Home closed, after. Trees, the field and the fixture's
# keys are kept as evidence (paste-again/, double-click/).
paste_again="$work/paste-again"
double_click="$work/double-click"
# dictations_tab <folder>: the panel open by a real click on Hyper, its tree in opened.jsonl; a
# real click on the Dictations tab at its frame, the tree after in dictations.jsonl.
dictations_tab() {
  # shellcheck disable=SC2086 # the bubble's "x y"
  "$gesture" click $bubble
  until_n 10 panel_read || { say "#   no window titled $PANEL_TITLE 10 s after a click on Hyper"; return 1; }
  cp "$work/panel/tree.jsonl" "$1/opened.jsonl"
  if at=$(panel_point "$work/panel/tree.jsonl" tab:dictations); then
    # shellcheck disable=SC2086 # the tab's "x y"
    "$gesture" click $at
    sleep 1
  else
    missed_click "no point for the tab Dictations"
  fi
  panel_read && cp "$work/panel/tree.jsonl" "$1/dictations.jsonl"
}
if [ -n "${bubble:-}" ] && [ -n "${RIG_READER:-}" ]; then
  mkdir -p "$paste_again" "$double_click" "$work/panel"
  sql "SELECT id || char(9) || text FROM dictations WHERE state = 'done' ORDER BY id DESC LIMIT 1" > "$paste_again/newest.tsv"
  cp "$paste_again/newest.tsv" "$double_click/newest.tsv"
  front
  fx "clear"
  fx "select 0 0"
  sleep 0.5
  if dictations_tab "$paste_again"; then
    from=$(wc -l < "$flog")
    "$gesture" key down hid
    sleep 0.3
    "$gesture" key cmd_return hid
    sleep 2
    panel_read && cp "$work/panel/tree.jsonl" "$paste_again/after.jsonl"
    fx "value $paste_again/value.txt"
    sleep 1
    tail -n +$((from + 1)) "$flog" | grep '^keydown ' > "$paste_again/keys.txt" || true
    # 5.4: HyperMe's own ⌘V let nothing go, so a real Esc still closes the panel and never
    # reaches the fixture.
    from=$(wc -l < "$flog")
    "$gesture" key escape hid
    if until_n 5 panel_gone; then echo yes > "$paste_again/gone.txt"; else say "#   the panel still on screen 5 s after Escape"; fi
    sleep 0.5
    tail -n +$((from + 1)) "$flog" | grep '^keydown ' > "$paste_again/esc-keys.txt" || true
    # Closed whatever happened, so the double-click below starts from a closed panel.
    # shellcheck disable=SC2086 # the bubble's "x y"
    panel_gone || { rig_post /rig/key/escape > /dev/null; until_n 5 panel_gone; } \
      || { "$gesture" click $bubble; until_n 5 panel_gone; } \
      || say "#   the panel still on screen after Esc, the rig's Esc and a click on Hyper"
  fi
  clip_was=$(pbpaste 2> /dev/null)
  if dictations_tab "$double_click"; then
    cp "$double_click/dictations.jsonl" "$double_click/opened.jsonl" 2> /dev/null
    id=$(cut -f1 "$double_click/newest.tsv")
    if at=$(panel_point "$double_click/opened.jsonl" "row:dictation:$id"); then
      # shellcheck disable=SC2086 # the row's "x y"
      "$gesture" doubleclick $at
      sleep 1
      pbpaste > "$double_click/clip.txt" 2> /dev/null
      until_n 10 home_is_open && until_n 10 home_at "#history/$id"
      home_hash > "$double_click/hash.txt"
      until_n 5 panel_gone && echo yes > "$double_click/gone.txt"
    else
      missed_click "no point for the newest dictation's row"
    fi
    if home_is_open; then gone_home; fi
    panel_gone || { "$gesture" key escape hid; until_n 5 panel_gone; }
  fi
  printf '%s' "$clip_was" | pbcopy
fi
report_check panel_paste_again paste_again_verdict "$paste_again"
report_check panel_double_click_opens_history double_click_verdict "$double_click"

# Spec 1049 slice 6: Rust's notes on the panel (rig.rs, `GET /rig/panel-log`) from the start's own
# stand-in. panel_log_count: how many there are so far (0 when unread); panel_log_since <n>: those
# after the first <n>, as a JSON array (nothing when unread, which the verdicts call red).
panel_log_count() { rig_get /rig/panel-log | jq -er 'length' 2> /dev/null || echo 0; }
panel_log_since() { rig_get /rig/panel-log | jq -c --argjson n "$1" '.[$n:]' 2> /dev/null; }

# Spec 1049 AC-6: Hyper is dragged to the right third of the screen, where the panel opens beside
# it, up and to its left (straight above, at the bottom centre, it would slide and never hop); a
# click on Hyper opens the panel; a 10 s drag of Hyper towards the left edge of the screen, through
# the hop to the panel's other side; the sampler (rig-windows frames) records
# both frames from the window server at 60 a second, from just before the press to about 3 s past
# the drop, so the frames after it show the panel still open; Escape closes the panel. Rust's
# notes from just before the click (drag-log.json) say its first side, each hop's `placed`, the
# side Hyper was told, and the drop (drag_full_verdict).
# Added red in slice 1 (rig/awaiting-checks.txt); slice 6 brings the hop and the notes. The
# samples are kept as evidence (drag.tsv).
if [ -n "${bubble:-}" ]; then
  # shellcheck disable=SC2086 # the bubble's "x y"
  "$gesture" drag $bubble 880 "${bubble#* }" 1 > "$work/drag-start.txt" 2>&1 || true
  sleep 1
  if bubble_up; then bubble=$(bubble_centre "$work/windows.tsv" "$pid"); fi
  log_from=$(panel_log_count)
  # shellcheck disable=SC2086 # the bubble's "x y"
  "$gesture" click $bubble
  sleep 1
  rw frames "$pid" 14 "$work/drag.tsv" > "$work/drag-sampler.txt" 2>&1 &
  sampler=$!
  sleep 0.5
  "$gesture" drag "${bubble% *}" "${bubble#* }" 300 "${bubble#* }" 10 > "$work/drag-gesture.txt" 2>&1 || true
  wait "$sampler" || true
  panel_log_since "$log_from" > "$work/drag-log.json"
  "$gesture" key escape hid
fi
# With no bubble to drag there are no samples, and the verdict says it was not measured.
report_check panel_follows_drag drag_full_verdict "$work/drag.tsv" "$work/drag-log.json"
# Evidence, not a verdict: one memory reading of run 1, so a run without the soak still shows
# whether the app's WebKit helpers were found (run3/memory.txt).
app_kib run1 > /dev/null
stop

# --- Run 2: an answer card -----------------------------------------------------------------------

front
held=$(sel_of "$last_front")
fx "mark watch"
if start_app run2 "data_dir = \"$work/run2/data\"
logs_dir = \"$work/run2/logs\"
[speech]
transcript = \"hyper what is a leap year\"
delay_ms = 120
[cleanup]
text = \"$answer\"
[[keys]]
at_ms = 25000
hold_ms = 1600"; then
  if until_n 90 card_shown; then
    moment card_shown "$held"
    sleep 1
    windows_now card
    look_capture card "$(panel_window "$work/look/windows-card.tsv" "$pid")"
    # Evidence, not a verdict: the card's words, which say so when its keys are unavailable.
    js pill "return document.getElementById('card').innerText" > "$work/card.txt" 2>&1 || true
    "$gesture" key escape hid
    if until_n 10 card_gone; then moment card_dismissed "$held"; else echo "card_dismissed $held" >> "$expect"; say "#   the card still shown 10 s after Escape"; fi
  else
    printf 'card_shown %s\ncard_dismissed %s\n' "$held" "$held" >> "$expect"
    js pill "const c = document.getElementById('card'); return c ? c.innerText : 'no card'" > "$work/card.txt" 2>&1 || true
    say "#   no answer card in 90 s"
  fi
  fx "mark unwatch"
  stop
else
  stop
  fx "mark unwatch"
  printf 'card_shown -\ncard_dismissed -\n' >> "$expect"
  say "#   run 2: the rig build's driver did not answer in 60 s"
fi

report_check focus_stays focus_verdict "$flog" "$expect" "$fixture_pid_logged"
report_check native_look look_verdict "$look_results"

# On a workday from 06:00 the morning card is up after a start, and its ↵ opens Home, which takes the
# keyboard (run 52231362934). With it up the black pill is 96 pt wide (R-7; run 52349448283).
no_start_card() { # <run>
  if page_has pill "Good morning"; then say "#   run $1: the morning card was up, and is put away"; fi
  clear_pill
  until_n 5 card_gone || say "#   run $1: a card of the start is still shown 5 s after it was dismissed"
}

# --- Run 2d: a dictation at its limit (#1233) -----------------------------------------------------

# One press held past a limit of 30 s: the window that draws the dictation captured for 65 s, from
# before the press to after the end, then the words in each capture read by macOS's recogniser. Read
# afterwards, in one process: the recogniser is slow to start, and would leave seconds out. By the
# look the app says at start (spec 1364, section 8) that window is Hyper's own or the black pill's,
# which is gone when nothing records: those moments are kept too, as `-`.
countdown="$work/countdown"
look=""
mkdir -p "$countdown"
: > "$countdown/readings.tsv"
front
if start_app countdown "data_dir = \"$countdown/data\"
logs_dir = \"$countdown/logs\"
max_length_s = 30
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
[[keys]]
at_ms = 35000
hold_ms = 40000"; then
  sleep "$SETTLED_S" # #1221
  no_start_card 2d
  look=$(dictation_look "$work/app-countdown.out")
  # shellcheck disable=SC2209 # a function's name
  dictation_drawn=bubble_window
  if [ "$look" = black ]; then dictation_drawn=dictation_window; fi
  ends=$(($(now_ms) + 65000))
  i=1000
  shots=()
  while [ "$(now_ms)" -lt "$ends" ]; do
    i=$((i + 1))
    rw list > "$countdown/windows.tsv" 2> /dev/null
    if ! n=$("$dictation_drawn" "$countdown/windows.tsv" "$pid"); then
      if [ "$look" = black ] && pill_gone "$countdown/windows.tsv" "$pid"; then printf '%s\t-\t-\t\n' "$(now_ms)" >> "$countdown/captures.tsv"; fi
    elif screencapture -x -o -l "$n" "$countdown/$i.png" 2> /dev/null; then
      size=$(awk -F'\t' -v n="$n" '$1 == n { print $8 "\t" $9 }' "$countdown/windows.tsv")
      printf '%s\t%s\n' "$(now_ms)" "$size" >> "$countdown/captures.tsv"
      shots+=("$countdown/$i.png")
    fi
    sleep 0.25
  done
  if [ "${#shots[@]}" -gt 0 ] && rw words "${shots[@]}" > "$countdown/words.txt" 2> /dev/null; then
    # The words go to the captures in order; a moment without the window took none.
    awk -F'\t' -v words="$countdown/words.txt" '$2 == "-" { print; next } { if ((getline line < words) < 1) line = ""; print $0 "\t" line }' \
      "$countdown/captures.tsv" > "$countdown/readings.tsv"
  fi
else
  say "#   run 2d: the rig build's driver did not answer in 60 s"
fi
stop
report_check bubble_countdown bubble_countdown_verdict "$countdown/readings.tsv" "$look"

# --- Run 2b: a Dock click (#1028) ------------------------------------------------------------------

# Run 1's history, so History has dictations to correct. The walkthrough off: the runner grants no
# permission, so an app opened again would show it instead of Home. Home open puts the app in the
# Dock; with the fixture in front, a real click on its tile, a real ⌘Tab and a real click on Home
# must each bring Home to the front with its open correction kept (the owner, 17 December), and a
# Dock click must bring back a minimised Home. With Home closed the rig build has no tile,
# so the event the Dock sends (scripts/rig-reopen.swift) opens it again, at its home page.
dock_open=""
dock_switched=""
dock_clicked=""
dock_minimised=""
dock_closed=""
reopen="$work/rig-reopen"
# shellcheck disable=SC2329 # called through until_n
home_shown() { [ "$(js home "return document.visibilityState")" = '"visible"' ]; }
# shellcheck disable=SC2329 # called through until_n
home_hidden() { [ "$(js home "return document.visibilityState")" = '"hidden"' ]; }
# The front app's pid in a state line the fixture wrote.
front_of() { grep "^state $1 " "$flog" | tail -1 | sed -n 's/.* front=\([0-9]*\).*/\1/p'; }
# home_up: Home has come to the front and stays there, looked at twice 0.5 s apart (home_settled).
# shellcheck disable=SC2329 # called through until_n
home_up() {
  local tag="up-$RANDOM"
  rw list > "$work/home-windows.tsv" 2> /dev/null
  sleep 0.5
  rw list > "$work/home-windows-later.tsv" 2> /dev/null
  fx "state $tag"
  sleep 0.5
  # shellcheck disable=SC2046 # two numbers
  home_settled "$work/home-windows.tsv" "$work/home-windows-later.tsv" "$pid" "$(front_of "$tag")" $(field_centre)
}
# come_back <dock|switch|click>: the fixture in front (its own log says so), then the way back a
# person takes: a real click on the app's Dock tile, a real ⌘Tab, or a real click on Home's title
# strip; then the app in front. Otherwise the reason.
come_back() {
  local tag="back-$RANDOM" at=""
  front
  if [ "$(front_of "$last_front")" != "$fixture_pid_logged" ]; then
    echo "the fixture was not in front before (front: $(front_of "$last_front"))"
    return 1
  fi
  case $1 in
    dock) "$gesture" dock "$pid" > "$work/come-back.txt" 2>&1 ;;
    switch) "$gesture" switch > "$work/come-back.txt" 2>&1 ;;
    # The middle of Home's title strip, found through accessibility: no control there, so the
    # click only brings it forward (the page's screenX and screenY are not the window's).
    click) at=$("$gesture" title "$pid" 2> "$work/come-back.txt") ;;
  esac || { echo "$1${at:+ at $at}: $(head -1 "$work/come-back.txt")"; return 1; }
  sleep 3
  fx "state $tag"
  sleep 1
  if [ "$(front_of "$tag")" != "$pid" ]; then
    echo "the app did not come to the front (front: $(front_of "$tag")${at:+, clicked at $at})"
    return 1
  fi
}
# home_came_back <dock|switch|click>: Home's correction after that way back: kept, or why not.
home_came_back() {
  local why
  if ! why=$(come_back "$1"); then
    echo "did not come back: $why"
  elif ! correction_kept; then
    echo "lost: $(js home 'return location.hash')"
  else
    echo kept
  fi
}
data_dir="$work/data"
# Home's own saved place (home-window.json, home.rs), 516 of its 720 points off the right of the
# runner's 1024 by 768 display: Home must open wholly on the display (#1061).
home_frame=""
printf '{"x":820,"y":40,"width":720,"height":480}' > "$data_dir/home-window.json"
if ! swiftc -O "$root/scripts/rig-reopen.swift" -o "$reopen" 2> "$work/rig-reopen-build.txt"; then
  dock_closed="not run: scripts/rig-reopen.swift did not compile"
fi
if HYPERME_NO_WALKTHROUGH=1 start_app dock "data_dir = \"$data_dir\"
logs_dir = \"$work/dock/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\""; then
  if dock_why=$(open_correction); then
    sleep "$SETTLED_S" # #1221
    # The fixture is raised once, so only after Home has come up (#1244).
    until_n 10 home_up || say "#   run 2b: Home not in front over the fixture's field at rest in about 30 s"
    home_frame=$("$gesture" frame "$pid" 2>&1)
    dock_open=$(home_came_back dock)
    # The owner's question of 17 December: ⌘Tab and a click on Home keep it too.
    # ⌘Tab goes back to the app used before the fixture, which is HyperMe only once the Dock click
    # brought it forward.
    if [ "$dock_open" = kept ]; then
      dock_switched=$(home_came_back switch)
      dock_clicked=$(home_came_back click)
    else
      dock_switched="not run: the Dock click did not keep Home"
      dock_clicked="not run: the Dock click did not keep Home"
    fi
    # A real click on Home's minimise button (the page may not minimise its own window).
    if ! "$gesture" minimise "$pid" > "$work/minimise.txt" 2>&1; then
      dock_minimised="not run: $(head -1 "$work/minimise.txt")"
    elif ! until_n 10 home_hidden; then
      dock_minimised="not run: Home did not minimise"
    elif ! dock_why=$(come_back dock); then
      dock_minimised="did not come back: $dock_why"
    elif ! until_n 10 home_shown; then
      dock_minimised="still minimised"
    elif ! correction_kept; then
      dock_minimised="restored, the correction lost: $(js home 'return location.hash')"
    else
      dock_minimised=restored
    fi
  else
    dock_open="not run: $dock_why"
    dock_switched="not run: $dock_why"
    dock_clicked="not run: $dock_why"
    dock_minimised="not run: $dock_why"
    home_frame="not run: $dock_why"
  fi
  gone_home
  if [ -z "$dock_closed" ]; then
    if ! home_is_closed; then
      dock_closed="not run: Home did not close"
    elif ! "$reopen" "$pid" 2> "$work/rig-reopen.txt"; then
      dock_closed="not sent: $(head -1 "$work/rig-reopen.txt")"
    elif ! until_n 10 home_is_open; then
      dock_closed="Home did not open"
    elif until_n 10 at_home; then
      dock_closed=home
    else
      dock_closed="opened at $(js home 'return location.hash')"
    fi
  fi
  stop
else
  stop
  say "#   run 2b: the rig build's driver did not answer in 60 s"
fi
data_dir=""
report_check dock_click_keeps_home dock_verdict "$dock_open" "$dock_minimised" "$dock_closed" "$dock_switched" "$dock_clicked"
report_check home_on_screen home_on_screen_verdict "$home_frame" "40 720 480"

# --- Run 2f: real trackpad flicks in History and on the calendar (#1191) -----------------------

# A start of its own with 1,000 dictations of many lengths seeded in its history (30 to 120 words,
# so a page of 50 is several thousand points tall), so the list is long and the flick up from deep
# in it crosses rows never drawn; Home opens on History
# (HYPERME_OPEN_HOME) at a place on the display, brought forward with a real click on its title.
# The page records itself once a frame while `gesture scroll` posts a flick (the finger's phases,
# then the momentum's): down over rows not yet drawn, back up over the rows it measured, and up
# from deep in the list over rows never drawn (flick_verdict). Then the calendar's grid gets a
# flick of its own (calendar_flick_verdict). Recordings and the helper's events in flick/.
flick="$work/flick"
data_dir="$flick/data"
mkdir -p "$data_dir/history"
printf '{"x":60,"y":40,"width":900,"height":680}' > "$data_dir/home-window.json"
flick_down="$flick/down.json"
flick_up="$flick/up.json"
flick_cold="$flick/cold.json"
flick_cal="$flick/calendar.json"
flick_top="$flick/top.json"
flick_seen="$flick/seen.json"
history_seed_sql "$(($(date +%s) * 1000))" > "$flick/seed.sql"
flick_ready=""
sqlite3 "$data_dir/history/history.sqlite3" < "$flick/seed.sql" 2> "$flick/seed.txt" || flick_ready="the history could not be seeded: $(head -1 "$flick/seed.txt")"
# flick_point <selector>: the global point at the middle of that element of Home's page: Home's
# window frame from the gesture helper, its title strip the frame's height less the page's.
flick_point() {
  local fx fy fh rest at
  read -r fx fy _ fh rest <<< "$("$gesture" frame "$pid" 2> /dev/null)"
  at=$(js home "const b = document.querySelector('$1')?.getBoundingClientRect(); return b ? [b.left + b.width / 2, b.top + b.height / 2, innerHeight].join(' ') : ''" | jq -r .)
  [ -n "$at" ] && [[ "${fh:-}" =~ ^[0-9]+$ ]] || return 1
  # shellcheck disable=SC2086 # three numbers
  set -- $at
  awk -v fx="$fx" -v fy="$fy" -v fh="$fh" -v x="$1" -v y="$2" -v ih="$3" 'BEGIN { printf "%d %d\n", fx + x, fy + (fh - ih) + y }'
}
# The page's own record of a flick, once a frame (a readout for this check only): History's rows
# and day headings in view, or the calendar window's top in hours.
history_recorder="const main = document.querySelector('main'); const r = window.__flick = {frames: [], wheel: 0, on: true};
  r.count = () => r.wheel++; main.addEventListener('wheel', r.count, {passive: true});
  const tick = () => { if (!r.on) return; const m = main.getBoundingClientRect(); const l = document.getElementById('list').getBoundingClientRect(); const els = [];
    for (const e of document.querySelectorAll('#list .row, #list .day')) { const b = e.getBoundingClientRect(); const top = b.top - m.top;
      if (top + b.height > 0 && top < m.height) els.push([e.dataset.id ? 'r' + e.dataset.id : 'd' + e.textContent, Math.round(top * 10) / 10, Math.round(b.height * 10) / 10]); }
    r.frames.push([Math.round(performance.now()), Math.round(main.scrollTop), Math.round(m.height), Math.round(l.top - m.top), Math.round(l.bottom - m.top), els]); requestAnimationFrame(tick); };
  requestAnimationFrame(tick); return true"
calendar_recorder="const g = document.querySelector('.grid'); const r = window.__flick = {frames: [], wheel: 0, on: true}; r.count = () => r.wheel++; g.addEventListener('wheel', r.count, {passive: true});
  const tick = () => { if (!r.on) return; const P = g.clientHeight / Number(g.dataset.hours); const h = g.querySelector('.hour');
    const top = h ? parseInt(h.textContent, 10) - parseFloat(h.style.top) / P : Number(g.dataset.start);
    r.frames.push([Math.round(performance.now()), Number(g.dataset.start), Math.round(top * 1000) / 1000]); requestAnimationFrame(tick); };
  requestAnimationFrame(tick); return true"
# flick_record <recorder> <selector> <dy> <out>: the recorder on, a flick at the middle of that
# element, 2 s for the momentum and the settle, the recorder off; the recording in <out>. The
# morning card (it rises on a start from 06:00) can lie over Home's middle and take the flick, so
# it is dismissed first; any other window there is named, its list kept (run 51259004857).
flick_record() {
  local at posted
  if page_has pill "Good morning"; then
    clear_pill
    until_n 5 card_gone || say "#   run 2f: the morning card is still shown 5 s after it was dismissed"
  fi
  at=$(flick_point "$2") || { echo "no point for $2"; return 1; }
  rw list > "$4.windows.tsv" 2> /dev/null
  # shellcheck disable=SC2086 # the point's "x y"
  flick_on_home "$4.windows.tsv" "$pid" $at \
    || say "#   run 2f: under the flick on $2 at $at is $(window_at "$4.windows.tsv" $at), not Home"
  js home "$1" > /dev/null
  # shellcheck disable=SC2086 # the point's "x y"
  "$gesture" scroll $at "$3" 0.125 > "$4.events" 2>&1 || { echo "gesture scroll: $(tail -1 "$4.events")"; return 1; }
  sleep 2
  posted=$(tail -1 "$4.events")
  js home "const r = window.__flick; r.on = false; (document.querySelector('main')).removeEventListener('wheel', r.count); document.querySelector('.grid')?.removeEventListener('wheel', r.count);
    return JSON.stringify({posted: $(jq -n --arg p "$posted" '$p'), wheel: r.wheel, frames: r.frames})" | jq -r . > "$4"
}
flick_scroll_to() { js home "const m = document.querySelector('main'); m.scrollTop = $1; return m.scrollTop" > /dev/null; sleep 1; }
# History's list is showing: Home on History with its rows drawn (run 2f dictates nothing, so
# on_history's wait for the cleaned text never holds here).
# shellcheck disable=SC2329 # called through until_n
history_shown() { [ "$(js home "return location.hash.startsWith('#history') && !!document.querySelector('#list .row')")" = true ]; }
# Pages of 50 come as the end comes near. Each try first notes the rows drawn where the last one
# stopped (they are measured now) and that stop, then goes to the end again.
# A variable, not in the call: inside a quoted "$(...)" macOS's bash 3.2 expands {ids: [], stops: []}
# into two broken scripts (live run 51235965717).
history_long_js="const m = document.querySelector('main'); const w = window.__flickSeen = window.__flickSeen || {ids: [], stops: []};
  for (const r of document.querySelectorAll('#list .row')) w.ids.push('r' + r.dataset.id);
  w.stops.push(m.scrollTop); m.scrollTop = m.scrollHeight; return m.scrollHeight > 46000"
# shellcheck disable=SC2329 # called through until_n
history_long() { [ "$(js home "$history_long_js")" = true ]; }
# The cold flick's start <travel>: just above a loading stop deep in the list, so neither that
# stop's rows nor the one before's are drawn while a flick of <travel> points runs (the overscan
# is 600 pt each way), or empty when no stop is deep enough.
cold_start() {
  js home "const m = document.querySelector('main'); const vh = m.clientHeight; const s = [...new Set(window.__flickSeen.stops)].sort((a, b) => a - b);
    for (let k = s.length - 1; k > 0; k--) { const at = s[k] - vh - 1300; if (at > 20000 && at - $1 > s[k - 1] + vh + 600) return at; } return ''" | jq -r .
}
# shellcheck disable=SC2329 # called through until_n
grid_shown() { [ "$(js home "return !!document.querySelector('.grid .hour')")" = true ]; }
calendar_why=""
if [ -n "$flick_ready" ]; then
  say "#   run 2f: $flick_ready"
elif HYPERME_OPEN_HOME=history HYPERME_NO_WALKTHROUGH=1 start_app flick "data_dir = \"$data_dir\"
logs_dir = \"$flick/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
[google]
seed = \"$root/rig/google/panel.toml\"
[[google.accounts]]
label = \"rig\"
features = [\"gmail\", \"calendar\"]"; then
  if ! until_n 20 home_is_open || ! until_n 15 history_shown; then
    say "#   run 2f: Home did not open on History"
  else
    sleep "$SETTLED_S" # #1221
    "$gesture" title "$pid" > "$flick/title.txt" 2>&1 || say "#   run 2f: Home's title strip not clicked: $(tail -1 "$flick/title.txt")"
    sleep 1
    # Pages of 50 come as the end comes near: the list long enough for a flick from deep in it.
    until_n 30 history_long || say "#   run 2f: the list did not reach 46,000 pt"
    flick_scroll_to 2000
    flick_record "$history_recorder" main 1500 "$flick_down" || say "#   run 2f: the flick down was not recorded"
    flick_record "$history_recorder" main -1500 "$flick_up" || say "#   run 2f: the flick back up was not recorded"
    # The rows drawn so far, for the verdict to say how cold the cold flick was.
    { js home "return JSON.stringify(window.__flickSeen.ids)" | jq -r .; } > "$flick_seen" 2> /dev/null
    # As far as the flick up went, and half as far again (the cold one may glide further).
    travel=$(jq '.frames | (.[0][1] - .[-1][1]) | fabs * 1.5 | round' "$flick_up" 2> /dev/null || echo 3300)
    cold=$(cold_start "${travel:-3300}")
    if [ -z "$cold" ] || [ "$cold" = null ]; then
      say "#   run 2f: no loading stop deep enough for a cold flick: $(js home 'return JSON.stringify(window.__flickSeen.stops)')"
    else
      flick_scroll_to "$cold"
      flick_record "$history_recorder" main -1500 "$flick_cold" || say "#   run 2f: the flick up from deep in the list was not recorded"
    fi
    js home "location.hash = 'calendar'; return true" > /dev/null
    if until_n 15 grid_shown; then
      calendar_window=$(js home "const g = document.querySelector('.grid'); return g.dataset.start + ' ' + g.dataset.hours" | jq -r .)
      # shellcheck disable=SC2086 # the window's first hour and its hours
      flick_record "$calendar_recorder" .grid "$(calendar_flick_points $calendar_window)" "$flick_cal" || calendar_why="not recorded"
    else
      calendar_why="no hour grid on Calendar in 15 s"
    fi
    # Back from the calendar the list is new: nothing measured but the rows at its start. From 3,000
    # down the finger leaves the list 1,000 pt short of the start and the momentum, some 1,600 pt,
    # takes it there over rows not drawn yet (#1273). The list folds from about 700 pt on: the finger
    # must stop above that, or no momentum runs when it does.
    js home "location.hash = 'history'; return true" > /dev/null
    if until_n 15 history_shown; then
      flick_scroll_to 3000
      flick_record "$history_recorder" main -2000 "$flick_top" || say "#   run 2f: the flick to the top was not recorded"
    else
      say "#   run 2f: History not shown again in 15 s"
    fi
  fi
  stop
else
  stop
  say "#   run 2f: the rig build's driver did not answer in 60 s"
fi
[ -n "$calendar_why" ] && say "#   run 2f: calendar: $calendar_why"
data_dir=""
report_check history_flick_keeps_place flick_verdict "$flick_down" "$flick_up" "$flick_cold" "$flick_seen"
report_check history_flick_reaches_top flick_top_verdict "$flick_top" r1000
report_check calendar_flick_settles calendar_flick_verdict "$flick_cal"

# --- Run 2d: a hovered mail row and the panel's keys (spec 1049 slice 3, AC-8, R-10, 5.4, 5.6) -

# A start of its own with the panel's Google seed (rig/google/panel.toml: thread-t1 waits for a
# reply), pulled through Gmail's Review, so To do has a mail row. A real click on Hyper opens the
# panel; the real pointer rests on the mail row's frame, as the accessibility reader finds it, for
# 700 ms (250 ms before it grows, then 160 ms of growth), then leaves for a point left of the
# panel for 700 ms (120 ms before it collapses, then 120 ms). The trees are kept as evidence
# (hover/), and Escape closes the panel.
hover="$work/hover"
panel_look="$work/look/panel-results.txt"
: > "$panel_look"
# look_panel <name> <tree>: the panel's capture, without what changes with the day; none when the tree
# does not say where that is. HyperMe's day starts at 04:00: a run between 00:00 and 04:00 on the
# runner's clock (UTC) sees the day before, without the seeded event, so it has no captures.
look_panel() {
  local ignored
  windows_now "$1"
  if ! ignored=$(panel_look_ignored "$2"); then
    say "#   $1: the date, the event or the mail is not in the panel's tree"
    return 0
  fi
  # shellcheck disable=SC2086 # the width, then one word a rectangle
  look_results=$panel_look look_capture "$1" "$(native_panel_window "$work/look/windows-$1.tsv")" $ignored
}
data_dir="$work/hover/data"
if [ -n "${RIG_READER:-}" ] && HYPERME_NO_WALKTHROUGH=1 start_app hover "data_dir = \"$data_dir\"
logs_dir = \"$work/hover/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
[google]
seed = \"$root/rig/google/panel.toml\"
[[google.accounts]]
label = \"rig\"
features = [\"gmail\", \"calendar\"]"; then
  mkdir -p "$hover" "$work/panel"
  has_reply_task thread-t1 rig || review gmail > /dev/null
  if ! until_n 20 has_reply_task thread-t1 rig; then
    say "#   run 2d: no Reply task for thread-t1 20 s after Gmail's Review"
  elif ! until_n 30 bubble_up; then
    say "#   run 2d: no bubble window of the app on screen in 30 s"
  else
    # #1221: the wait below must not hide the fault, so one click on the fixture's field looks for
    # it at that moment, in every run, as a check of its own (click_at_start_lets_go).
    # shellcheck disable=SC2046 # the field's "x y"
    start_click $(field_centre) "$stuck_clicks" "$work/start-click.txt"
    # The mail row's check is about the mail row, so it clicks a settled app.
    sleep "$SETTLED_S"
    until_n 10 bubble_up || say "#   run 2d: no bubble window of the app on screen 10 s after the wait"
    hyper_at=$(bubble_centre "$work/windows.tsv" "$pid")
    click_hyper "run 2d"
    until_n 10 panel_read || {
      say "#   run 2d: no window titled $PANEL_TITLE 10 s after a click on Hyper"
      keep_missing_panel hover first
    }
    cp "$work/panel/tree.jsonl" "$hover/opened.jsonl" 2> /dev/null
    # AC-12: the open panel once its motion is over, then the grown mail row.
    sleep 0.5
    look_panel panel "$hover/opened.jsonl"
    mail=$(panel_row "$work/panel/tree.jsonl" mail)
    if [ -n "$mail" ] && at=$(panel_point "$work/panel/tree.jsonl" "row:$mail"); then
      # shellcheck disable=SC2086 # the row's "x y"
      "$gesture" move $at
      sleep 0.7
      panel_read && cp "$work/panel/tree.jsonl" "$hover/over.jsonl"
      look_panel panel-row "$hover/over.jsonl"
      "$gesture" move 5 "${at#* }"
      sleep 0.7
      panel_read && cp "$work/panel/tree.jsonl" "$hover/away.jsonl"
    fi
    "$gesture" key escape hid
    until_n 5 panel_gone || say "#   run 2d: the panel still on screen 5 s after Escape"
    # Spec 1049 slice 3 (AC-8, 5.4, 5.6; the slice's reviews): the panel's keys as a hand types
    # them, with the fixture in front. A real click on Hyper; real ↓ to the mail row; ⇧↵ opens ⋯;
    # ↓ ↓ ↓ ↓ ↵ choose Not now (no item is lit when it opens, and the last ↓ stays on the last
    # item); ⌘Z brings the row back; a real letter typed into the fixture lets the keys go, and
    # the panel says "Click to choose". Closed and opened again: ↓ to the row, ⇧↵, and Esc closes
    # only the menu. None of these keys reach the fixture. Closed and opened a third time, with
    # nothing selected: a real ⇧↵ reaches the fixture's field (the coordinator's item 11). The
    # trees, menus and the fixture's keys are kept as evidence (menu-keys/).
    menu_keys="$work/menu-keys"
    mkdir -p "$menu_keys"
    # keys_since <line>: the keys the fixture received after that line of its log.
    keys_since() { tail -n +$(($1 + 1)) "$flog" | grep '^keydown ' || true; }
    # to_mail <tree>: real ↓ from no selection to the mail row of that tree.
    to_mail() {
      local downs k
      downs=$(panel_downs "$1" "$(panel_row "$1" mail)") || return 1
      for k in ${downs//,/ }; do
        "$gesture" key "$k" hid
        sleep 0.2
      done
      sleep 0.5
    }
    front
    keep_after_click first
    from=$(wc -l < "$flog")
    click_hyper "run 2d"
    if until_n 10 panel_read; then
      cp "$work/panel/tree.jsonl" "$menu_keys/opened.jsonl"
      if to_mail "$menu_keys/opened.jsonl"; then
        panel_read && cp "$work/panel/tree.jsonl" "$menu_keys/selected.jsonl"
        "$gesture" key shift_return hid
        until_n 5 menu_read
        cp "$work/panel/menu.jsonl" "$menu_keys/menu.jsonl" 2> /dev/null
        for k in down down down down return; do
          "$gesture" key "$k" hid
          sleep 0.3
        done
        sleep 1
        panel_read && cp "$work/panel/tree.jsonl" "$menu_keys/chose.jsonl"
        "$gesture" key cmd_z hid
        sleep 1
        panel_read && cp "$work/panel/tree.jsonl" "$menu_keys/undone.jsonl"
        # 5.4: a real letter typed into the fixture lets the panel keys go: "Click to choose".
        "$gesture" key a hid
        sleep 1
        panel_read && cp "$work/panel/tree.jsonl" "$menu_keys/letgo.jsonl"
      fi
      click_hyper "run 2d"
      until_n 5 panel_gone || say "#   run 2d: the panel still on screen 5 s after a click on Hyper"
      click_hyper "run 2d"
      if until_n 10 panel_read && to_mail "$work/panel/tree.jsonl"; then
        "$gesture" key shift_return hid
        until_n 5 menu_read
        cp "$work/panel/menu.jsonl" "$menu_keys/menu2.jsonl" 2> /dev/null
        "$gesture" key escape hid
        sleep 1
        menu_read
        cp "$work/panel/menu.jsonl" "$menu_keys/menu-after-escape.jsonl" 2> /dev/null
        panel_read && cp "$work/panel/tree.jsonl" "$menu_keys/after-escape.jsonl"
      fi
      # Every key the fixture got over all of that, raw; menu_keys_verdict tells the letter apart.
      # No log, no keys.txt: the verdict is then red, never "none received".
      if [ -r "$flog" ]; then keys_since "$from" > "$menu_keys/keys.txt"; fi
      click_hyper "run 2d"
      until_n 5 panel_gone || say "#   run 2d: the panel still on screen 5 s after a click on Hyper"
      click_hyper "run 2d"
      if until_n 10 panel_read; then
        cp "$work/panel/tree.jsonl" "$menu_keys/third.jsonl"
        from=$(wc -l < "$flog")
        "$gesture" key shift_return hid
        sleep 1
        keys_since "$from" > "$menu_keys/passed.txt"
        menu_read
        cp "$work/panel/menu.jsonl" "$menu_keys/menu-passed.jsonl" 2> /dev/null
        click_hyper "run 2d"
        until_n 5 panel_gone || say "#   run 2d: the panel still on screen 5 s after a click on Hyper"
      fi
    else
      say "#   run 2d: no window titled $PANEL_TITLE 10 s after a click on Hyper, for the panel's keys"
      keep_missing_panel hover keys
    fi
  fi
  stop
elif [ -n "${RIG_READER:-}" ]; then
  stop
  say "#   run 2d: the rig build's driver did not answer in 60 s"
fi
data_dir=""
report_check click_at_start_lets_go start_click_verdict "$work/start-click.txt"
report_check panel_mail_row_hover hover_verdict "$hover"
report_check panel_look look_verdict "$panel_look" "panel panel-row" "$PANEL_LOOK_PERMILLE"
report_check panel_menu_keys menu_keys_verdict "${menu_keys:-$work/menu-keys}"

# --- Run 2e: the panel and the keyboard, and the ask box (spec 1049 slice 5, AC-9, AC-10, #1107) -

# A start of its own, no Google account, one task so To do has a row (and its "Click to choose"
# line), the fixture in front, every key and click real (HID).
# Each check keeps its trees and the fixture's keys in a folder of its own under ask-box/:
#   focus/    the panel opened over the fixture, hovered, ↵ ↓ Esc: the fixture stays active and
#             key, its caret does not move, and none of those keys reach it (AC-9; the resize
#             from the grip is slice 6's)
#   release/  a real letter typed with the panel open reaches the fixture and lets the panel keys
#             go ("Click to choose"); a ↓ after it reaches the fixture too (5.4)
#   remind/   real ↓ ⇧↵ 2 put the to-do below the line and ⌘Z brings it back; ⇧↵ 6, "thursday" and
#             ↵ put it off by the field, and ⌘Z again; none of it reaches the fixture (spec 1291)
#   box/      a click in the ask box gives it the cursor; letters land in it and not in the
#             fixture; ⌘2 shows Chat with the text kept and the cursor still in the box; Tab and
#             ⌘4 do nothing; Esc lets the box go (the fixture key again) and keeps its text; a
#             second Esc closes the panel; three closes and opens, the box still takes the cursor
#   escape/   ⌥Space opens the panel with the cursor in the box; Esc gives the keyboard back: a
#             real letter then lands in the fixture's field (#1107)
#   held-*/   ⌥Space opens the panel and closes it again; the field's text and its caret
#             (held-caret) or selection (held-selection) are as before and the fixture received no
#             space bar; a plain space then reaches it. held-click: the same with the panel opened
#             by a click, the fixture key when ⌥Space closes it; the ask box's text is as it was.
#             held-repeat: the first ⌥Space held for 1.2 s opens it once. held-secure: the caret in
#             the password field, whose length is as it was (#1493)
#   outside/  a real click in the fixture's field closes the panel and puts the caret there (5.5)
#   again/    eight times, a real click on Hyper and a real Esc at about the same moment, in
#             either order; a second after, whether the window shows, whether Rust holds the
#             panel for open and what it last told Hyper (rounds.txt); at the end ⌥Space opens it
#             with the cursor in the box, a click on Hyper closes it, and a real letter (#1271)
#   paste/    with the panel open over the fixture (not key), a dictation's words are pasted into
#             the fixture's field, not only copied (issue 561: only a key panel holds a paste)
#   busy/     as paste/, with the app's main thread held for 2 s from the start of the paste (#1266)
#   key/      with the rig saying the native panel is key (`/rig/panels-key/native`, the moment
#             between a field letting go and the key passing back), a dictation is only copied:
#             the fixture's field stays empty (issue 561)
#   late/     no panel: the fixture is busy for 1.2 s when the ⌘V comes, and still gets the words (#1390)
#   copied/   no panel: something copied right after a paste is still there 3 s later (#1390)
#   quit/     no panel: the app is asked to quit right after a paste; the clipboard is back (#1390)
ask_box="$work/ask-box"
outside_ways="$work/outside-ways"
draft_follows="$work/draft-follows"
mkdir -p "$draft_follows"
# click_outside <folder>: a real click at the start of the fixture's field with the panel open;
# whether the panel went (gone) and the fixture's state (after.state). No click, and the folder's
# opened.jsonl taken away (not measured), when another window lies over that point.
click_outside() {
  local field x y h
  field=$(sed -n 's/^ready .* field=\([0-9-]*\),\([0-9-]*\),\([0-9]*\),\([0-9]*\).*/\1 \2 \3 \4/p' "$flog" | head -1)
  read -r x y _ h <<< "$field"
  if ! until_n 3 fixture_under $((x + 4)) $((y + h / 2)); then
    missed_click "$1: another window lies over the start of the fixture's field"
    rm -f "$1/opened.jsonl"
    return
  fi
  "$gesture" click $((x + 4)) $((y + h / 2))
  until_n 5 panel_gone && echo yes > "$1/gone"
  fixture_state "$1" after
}
data_dir="$work/ask-box/data"
if [ -n "${RIG_READER:-}" ] && HYPERME_NO_WALKTHROUGH=1 start_app ask-box "data_dir = \"$data_dir\"
logs_dir = \"$work/ask-box/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
[[tasks]]
title = \"Water the plants\""; then
  mkdir -p "$ask_box"/{focus,release,remind,box,escape,held-base,held-caret,held-selection,held-click,held-repeat,held-secure,outside,again,paste,busy,key,late,copied,quit} "$outside_ways"/{shortcut,drag} "$work/panel"
  if until_n 30 bubble_up; then
    sleep "$SETTLED_S" # #1221
    until_n 10 bubble_up || say "#   run 2e: no bubble window of the app on screen 10 s after the wait"
    hyper_at=$(bubble_centre "$work/windows.tsv" "$pid")
    # open_panel <folder>: a real click on Hyper, the panel read into <folder>/opened.jsonl.
    open_panel() {
      click_hyper "run 2e"
      until_n 10 panel_read && cp "$work/panel/tree.jsonl" "$1/opened.jsonl"
    }
    # close_panel: a real click on Hyper when the panel still shows.
    close_panel() {
      if panel_read; then
        click_hyper "run 2e"
        until_n 5 panel_gone || say "#   run 2e: the panel still on screen 5 s after a click on Hyper"
      fi
    }
    # keep <folder> <name>: the panel's tree now, kept as <folder>/<name>.jsonl.
    keep() { panel_read && cp "$work/panel/tree.jsonl" "$1/$2.jsonl"; }
    since() { tail -n +$(($1 + 1)) "$flog" | grep '^keydown ' || true; }

    # AC-9: focus stays in the fixture.
    d="$ask_box/focus"
    front
    fixture_state "$d" before
    from=$(wc -l < "$flog")
    if open_panel "$d"; then
      fixture_state "$d" open
      if at=$(panel_point "$d/opened.jsonl" tab:todo); then
        # shellcheck disable=SC2086 # the tab's "x y"
        "$gesture" move $at
        sleep 0.7
      fi
      # ↵ first, with nothing selected (AC-9: it reaches neither the fixture nor a row), then ↓.
      for k in return down; do
        "$gesture" key "$k" hid
        sleep 0.4
      done
      fixture_state "$d" keys
      "$gesture" key escape hid
      until_n 5 panel_gone && echo yes > "$d/gone"
      "$gesture" move 5 5
      fixture_state "$d" after
    fi
    since "$from" > "$d/keys.txt"
    close_panel

    # 5.4: a letter lets the keys go.
    d="$ask_box/release"
    front
    if open_panel "$d"; then
      from=$(wc -l < "$flog")
      "$gesture" key a hid
      sleep 1
      keep "$d" letgo
      "$gesture" key down hid
      sleep 1
      since "$from" > "$d/keys.txt"
    fi
    close_panel

    # Spec 1291 AC-13, AC-14: Remind me later with the keys, by a choice and by the field. Each time
    # the panel opens afresh, with nothing selected; the last ⌘Z leaves the to-do as it was.
    d="$ask_box/remind"
    # remind_choices <menu name>: real ↓ to the to-do, then ⇧↵; the menu kept by that name.
    remind_choices() {
      local downs k
      downs=$(panel_downs "$d/opened.jsonl" "$(panel_row "$d/opened.jsonl" task)") || return 1
      for k in ${downs//,/ } shift_return; do
        "$gesture" key "$k" hid
        sleep 0.4
      done
      until_n 5 menu_read
      cp "$work/panel/menu.jsonl" "$d/$1.jsonl" 2> /dev/null
    }
    front
    from=$(wc -l < "$flog")
    if open_panel "$d" && remind_choices menu; then
      "$gesture" key 2 hid
      sleep 1.5
      keep "$d" put
      "$gesture" key cmd_z hid
      sleep 1.5
      keep "$d" undone
    fi
    close_panel
    if open_panel "$d" && remind_choices menu2; then
      "$gesture" key 6 hid
      sleep 1
      keep "$d" field
      # Only into the box: with no field open the words would go to whatever has the keyboard.
      if box_has_cursor "$d/field.jsonl"; then
        "$gesture" type thursday hid
        sleep 0.5
        keep "$d" typed
        "$gesture" key return hid
        sleep 1.5
        keep "$d" thursday
        "$gesture" key cmd_z hid
        sleep 1.5
        keep "$d" restored
      fi
    fi
    since "$from" > "$d/keys.txt"
    close_panel

    # AC-10, #1107: the ask box takes the cursor and gives it back.
    d="$ask_box/box"
    front
    if open_panel "$d" && at=$(panel_point "$d/opened.jsonl" ask); then
      # shellcheck disable=SC2086 # the box's "x y"
      "$gesture" click $at
      sleep 1
      keep "$d" focused
      from=$(wc -l < "$flog")
      "$gesture" key a hid
      sleep 0.3
      "$gesture" key a hid
      sleep 1
      keep "$d" typed
      "$gesture" key cmd_2 hid
      sleep 1
      keep "$d" chat
      "$gesture" key tab hid
      sleep 1
      keep "$d" tab
      "$gesture" key cmd_4 hid
      sleep 1
      keep "$d" cmd4
      since "$from" > "$d/keys.txt"
      "$gesture" key escape hid
      sleep 1
      keep "$d" released
      fixture_state "$d" released
      "$gesture" key escape hid
      until_n 5 panel_gone && echo yes > "$d/gone"
      for n in 1 2 3; do
        if open_panel "$d" && at=$(panel_point "$d/opened.jsonl" ask); then
          # shellcheck disable=SC2086 # the box's "x y"
          "$gesture" click $at
          sleep 1
          keep "$d" "cycle-$n"
          "$gesture" key escape hid
          sleep 0.5
          "$gesture" key escape hid
          until_n 5 panel_gone
        else
          missed_click "run 2e: no panel, or no point for its ask box (round $n)"
        fi
      done
    else
      missed_click "run 2e: no panel, or no point for its ask box"
    fi
    close_panel

    # #1107: ⌥Space, then Esc, gives the keyboard back.
    d="$ask_box/escape"
    front
    "$gesture" key option_space hid
    if until_n 10 panel_read; then
      cp "$work/panel/tree.jsonl" "$d/opened.jsonl"
      "$gesture" key escape hid
      sleep 1
      fixture_state "$d" before
      from=$(wc -l < "$flog")
      "$gesture" key a hid
      sleep 1
      fixture_state "$d" after
      since "$from" > "$d/keys.txt"
    fi
    close_panel

    # #1493: ⌥Space is HyperMe's alone, with a caret in the fixture's field and with text selected.
    # `click`: opened by a click on Hyper, so the fixture is key when ⌥Space closes it. `repeat`:
    # the first press held down. `caret`: ⇧⌥Space too, which stays the app's. `secure`: the
    # caret in the password field, whose length alone is read.
    # `base`: the ask box's text before, in a panel a click opened and a click closes.
    front
    open_panel "$ask_box/held-base"
    close_panel
    for way in caret selection click repeat secure; do
      d="$ask_box/held-$way"
      fx "clear"
      front
      # The fixture reads its commands every 100 ms: the letters wait for the cursor.
      if [ "$way" = secure ]; then fx "focus secure"; sleep 0.5; fi
      "$gesture" type aaa hid
      sleep 0.5
      if [ "$way" = selection ]; then fx "select 0 2"; fi
      fx "value $d/value-before.txt"
      fixture_state "$d" before
      from=$(wc -l < "$flog")
      log_from=$(panel_log_count)
      case "$way" in
        click) open_panel "$d" ;;
        repeat) "$gesture" key option_space_held hid ;;
        *) "$gesture" key option_space hid ;;
      esac
      if until_n 10 panel_read; then
        cp "$work/panel/tree.jsonl" "$d/opened.jsonl"
        "$gesture" key option_space hid
        # Gone, and still gone a second later: a press that acts twice would open it again.
        until_n 5 panel_gone && sleep 1 && panel_gone && echo yes > "$d/gone"
        panel_log_since "$log_from" > "$d/panel-log.json"
        fx "value $d/value-after.txt"
        fixture_state "$d" after
        since "$from" > "$d/keys.txt"
        from=$(wc -l < "$flog")
        "$gesture" key space hid
        sleep 1
        since "$from" > "$d/plain.txt"
        if [ "$way" = caret ]; then
          from=$(wc -l < "$flog")
          "$gesture" key shift_option_space hid
          sleep 1
          since "$from" > "$d/shift.txt"
          if panel_read; then echo yes; else echo no; fi > "$d/shift-panel"
        fi
      fi
      close_panel
    done
    fx "focus text"

    # 5.5: a click outside closes the panel. The field first holds one letter: the password round
    # above leaves it empty.
    d="$ask_box/outside"
    front
    fx "clear"
    sleep 0.5
    "$gesture" key a hid
    sleep 0.5
    if open_panel "$d"; then
      click_outside "$d"
    fi
    close_panel

    # #1256: the same after ⌥Space, which opens the panel with the cursor in the box, and after a
    # real drag of Hyper with the panel open (dragged back after).
    # The field first holds one letter: with the texts of the checks before, the space ⌥Space typed
    # in the app in front until #1493 most likely wrapped or scrolled it, and a click at its left edge
    # put the caret at 73 (run 51713773706).
    d="$outside_ways/shortcut"
    front
    fx "clear"
    sleep 0.5
    "$gesture" key a hid
    sleep 0.5
    "$gesture" key option_space hid
    if until_n 10 panel_read; then
      cp "$work/panel/tree.jsonl" "$d/opened.jsonl"
      click_outside "$d"
    fi
    close_panel
    d="$outside_ways/drag"
    front
    if open_panel "$d"; then
      home_at=$hyper_at
      # shellcheck disable=SC2086 # Hyper's "x y"
      "$gesture" drag $hyper_at $((${hyper_at%% *} + 60)) "${hyper_at#* }" 1 > "$d/drag.txt" 2>&1 || true
      if until_n 10 hyper_rests; then hyper_at=$rest; fi
      if [ $((${hyper_at%% *} - ${home_at%% *})) -ge 30 ]; then
        if until_n 3 panel_read; then
          click_outside "$d"
        elif native_panel_gone; then
          echo yes > "$d/dragged-shut"
        else
          rm -f "$d/opened.jsonl"
          say "#   run 2e: the panel's tree was not read after the drag"
        fi
        close_panel
        # shellcheck disable=SC2086 # two points, "x y" each
        "$gesture" drag $hyper_at $home_at 1 > "$d/back.txt" 2>&1 || true
        if until_n 10 hyper_rests; then hyper_at=$rest; fi
      else
        rm -f "$d/opened.jsonl"
        say "#   run 2e: Hyper did not move with the panel open (at $hyper_at)"
      fi
    fi
    close_panel

    # #1271: a click on Hyper as the Esc closes the panel. The gesture's click is let go about
    # 420 ms after it starts, so it starts first and Esc comes from well before to just after.
    d="$ask_box/again"
    front
    if open_panel "$d"; then
      for ((n = 1; n <= PANEL_AGAIN_ROUNDS; n++)); do
        # The round before may have left it closed: open again, by a click of its own.
        if ! panel_read && ! open_panel "$d"; then
          # What the app did with the click, for the round the verdict calls not read (.txt: the
          # evidence leaves out .json, #1340).
          { date +%s; rig_get /rig/panel-log | jq -c '.[-20:]'; rig_get /rig/panel-selection; } > "$d/round-$n-missed.txt" 2>&1 || true
          say "#   run 2e: round $n: no panel 10 s after a click on Hyper (ask-box/again/round-$n-missed.txt)"
          continue
        fi
        # shellcheck disable=SC2086 # Hyper's "x y"
        "$gesture" click $hyper_at &
        click=$!
        sleep "$(echo 0.25 0.30 0.34 0.37 0.39 0.41 0.43 0.46 | cut -d ' ' -f "$n")"
        "$gesture" key escape hid
        wait "$click"
        sleep 1
        window=untold
        if native_panel_gone; then window=no; elif [ -n "$(native_panel_window "$work/native-panel.tsv")" ]; then window=yes; fi
        echo "$n window=$window rust=$(rig_get /rig/panel-selection | jq -r '.open' 2> /dev/null) hyper=$(rig_get /rig/panel-log | jq -r '[.[] | select(.what == "hyper_side")] | last.open' 2> /dev/null)" >> "$d/rounds.txt"
      done
      close_panel
      front
      "$gesture" key option_space hid
      until_n 10 panel_read && sleep 1 && keep "$d" box
      close_panel
      panel_gone && echo yes > "$d/gone"
      fixture_state "$d" before
      "$gesture" key a hid
      sleep 1
      fixture_state "$d" after
    fi
    close_panel

    # For the two dictations below: one more is done, and the fixture's field holds its words.
    # shellcheck disable=SC2329 # called through until_n
    dictated() { [ "$(done_count)" -gt "${was:-0}" ] 2> /dev/null; }
    # shellcheck disable=SC2329 # called through until_n
    field_holds() {
      fx "value $d/value.txt"
      sleep 0.3
      [ "$(cat "$d/value.txt" 2> /dev/null)" = "$cleaned" ]
    }
    # Issue 561, AC-9: a dictation with the panel open, not key, pastes into the fixture.
    d="$ask_box/paste"
    front
    fx "clear"
    sleep 0.5
    was=$(done_count)
    if open_panel "$d"; then
      rig_post /rig/press > "$d/press.json"
      until_n 30 dictated || say "#   run 2e: no done dictation 30 s after the press"
      # The paste lands after the store's done: the field is read until it holds the words, for
      # about 5 s (six reads); the verdict reads the last value.
      until_n 3 field_holds || say "#   run 2e: the fixture's field did not hold the dictated words about 5 s after it was done"
      keep "$d" after
      until_n 5 newest_traced || say "#   run 2e: the dictation's trace was not written 5 s after it was done"
      outcome_of_newest > "$d/outcome.txt" 2>&1 || true
    fi
    close_panel

    # #1266 AC-6: the same with the app's main thread held for 2 s from the start of the paste, after
    # the box was used: the words still land in the fixture's field.
    d="$ask_box/busy"
    front
    fx "clear"
    sleep 0.5
    was=$(done_count)
    if open_panel "$d"; then
      rig_post /rig/hold-main/2000 > "$d/hold.json"
      rig_post /rig/press > "$d/press.json"
      until_n 30 dictated || say "#   run 2e: no done dictation 30 s after the press with the main thread held"
      until_n 3 field_holds || say "#   run 2e: the fixture's field did not hold the dictated words about 5 s after it was done, the main thread held"
      sleep 2
      keep "$d" after
      until_n 5 newest_traced || say "#   run 2e: the dictation's trace was not written 5 s after it was done"
      outcome_of_newest > "$d/outcome.txt" 2>&1 || true
      rig_get /rig/key-state > "$d/key-state.json" 2>&1 || true
      rig_post /rig/hold-main/0 > /dev/null
    fi
    close_panel

    # Issue 561: a key panel holds the paste. The override is turned off whatever happens.
    d="$ask_box/key"
    front
    fx "clear"
    sleep 0.5
    was=$(done_count)
    if [ "$(rig_post /rig/panels-key/native | jq -r '.panels_key // empty' 2> /dev/null)" = native ]; then
      echo yes > "$d/override"
      # shellcheck disable=SC2329 # called through until_n
      dictated_again() { [ "$(done_count)" -gt "${was:-0}" ] 2> /dev/null; }
      rig_post /rig/press > "$d/press.json"
      if until_n 30 dictated_again; then echo yes > "$d/dictated"; else say "#   run 2e: no done dictation 30 s after the press with a key panel"; fi
      # The trace is written after the paste or copy is decided, so once it is there a paste that
      # was going to land has had its turn; the field is read after it, then once more a second on.
      until_n 5 newest_traced || say "#   run 2e: the dictation's trace was not written 5 s after it was done"
      outcome_of_newest > "$d/outcome.txt" 2>&1 || true
      sleep 1
      fx "value $d/value.txt"
      sleep 1
    fi
    rig_post /rig/panels-key/off > /dev/null

    # #1390 AC-1, AC-2: the app in front is busy when the ⌘V comes and reads the clipboard late.
    d="$ask_box/late"
    front
    fx "clear"
    printf 'rig-live late %s' "$RANDOM$RANDOM" | pbcopy
    pbpaste > "$d/clip-before.txt" 2> /dev/null
    fx "slow-paste 1200"
    sleep 0.5
    was=$(done_count)
    rig_post /rig/press > "$d/press.json"
    until_n 30 dictated || say "#   run 2e: no done dictation 30 s after the press into a busy app"
    until_n 5 newest_traced || say "#   run 2e: the dictation's trace was not written 5 s after it was done"
    outcome_of_newest > "$d/outcome.txt" 2>&1 || true
    # Past the 1.2 s the app is busy and the 2 s until the clipboard is put back.
    sleep 4
    pbpaste > "$d/clip-after.txt" 2> /dev/null
    fx "value $d/value.txt"
    fx "slow-paste 0"
    sleep 0.5
    grep '^slow-paste ' "$flog" | tail -1 > "$d/held.txt"

    # The moment the dictated words are on the clipboard; fails after about 15 s.
    words_on_clipboard() {
      local _
      for _ in $(seq 300); do
        if [ "$(pbpaste 2> /dev/null)" = "$cleaned" ]; then return 0; fi
        sleep 0.05
      done
      return 1
    }

    # #1390 AC-3: something copied while the dictation is on the clipboard is kept.
    d="$ask_box/copied"
    front
    fx "clear"
    printf 'rig-live before %s' "$RANDOM$RANDOM" | pbcopy
    was=$(done_count)
    rig_post /rig/press > "$d/press.json" &
    press_pid=$!
    if words_on_clipboard; then
      sleep 0.3
      printf 'rig-live copied %s' "$RANDOM$RANDOM" > "$d/copied.txt"
      pbcopy < "$d/copied.txt"
      sleep 3
      pbpaste > "$d/clip-after.txt" 2> /dev/null
    fi
    wait "$press_pid" 2> /dev/null
    until_n 30 dictated || say "#   run 2e: no done dictation 30 s after the press before a copy"
    until_n 5 newest_traced || say "#   run 2e: the dictation's trace was not written 5 s after it was done"

    # #1390 AC-6: the app is asked to quit while the dictation is still on the clipboard. Last,
    # since it ends the app.
    d="$ask_box/quit"
    front
    fx "clear"
    printf 'rig-live quit %s' "$RANDOM$RANDOM" | pbcopy
    pbpaste > "$d/clip-before.txt" 2> /dev/null
    rig_post /rig/press > "$d/press.json" &
    press_pid=$!
    if words_on_clipboard; then
      on_clipboard=$(now_ms)
      fx "quit-app $pid"
      for _ in $(seq 200); do
        if gone; then break; fi
        sleep 0.05
      done
      echo "$(($(now_ms) - on_clipboard))" > "$d/took.txt"
      pbpaste > "$d/clip-after.txt" 2> /dev/null
      if gone; then
        wait "$pid"
        echo "$?" > "$d/code.txt"
        pid=""
        session=""
      fi
    fi
    wait "$press_pid" 2> /dev/null
  else
    say "#   run 2e: no bubble window of the app on screen in 30 s"
  fi
  stop
elif [ -n "${RIG_READER:-}" ]; then
  stop
  say "#   run 2e: the rig build's driver did not answer in 60 s"
fi
# #1256, two starts of their own. `hidden`: Hyper hidden while idle, the panel opened with ⌥Space.
# `draft`: a Draft on thread-t1 shows; a real click on Hyper parks it and opens the panel, and a
# click outside closes the panel and brings the Draft back; then the same once more, now that a
# parked Draft has returned (`returned`). The fixture's field holds a letter meanwhile, so `front`
# leaves the caret after it and only a click that lands brings it to the start.
fx "clear"
front
"$gesture" key a hid
data_dir="$outside_ways/hidden-start/data"
if [ -n "${RIG_READER:-}" ] && HYPERME_NO_WALKTHROUGH=1 start_app outside-hidden "hide_hyper = true
data_dir = \"$data_dir\"
logs_dir = \"$outside_ways/hidden-start/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\""; then
  d="$outside_ways/hidden"
  mkdir -p "$d" "$work/panel"
  sleep "$SETTLED_S" # #1221
  front
  if bubble_up; then
    say "#   run 2e: Hyper is on screen in the start that hides it"
  else
    "$gesture" key option_space hid
    if until_n 10 panel_read; then
      cp "$work/panel/tree.jsonl" "$d/opened.jsonl"
      click_outside "$d"
    fi
  fi
  stop
elif [ -n "${RIG_READER:-}" ]; then
  stop
  say "#   run 2e: the rig build's driver did not answer in 60 s (hidden)"
fi
data_dir="$outside_ways/draft-start/data"
if [ -n "${RIG_READER:-}" ] && HYPERME_NO_WALKTHROUGH=1 start_app outside-draft "data_dir = \"$data_dir\"
logs_dir = \"$outside_ways/draft-start/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
[google]
seed = \"$root/rig/google/panel.toml\"
[[google.accounts]]
label = \"rig\"
features = [\"gmail\", \"gmail.drafts\", \"calendar\"]"; then
  mkdir -p "$outside_ways"/{draft,returned} "$work/panel"
  # shellcheck disable=SC2034 # read by draft_shown (scripts/rig-e2e-lib.sh)
  draft_words=$cleaned
  sleep "$SETTLED_S" # #1221
  why=$(open_draft thread-t1 rig)
  if [ -n "$why" ] || ! until_n 20 draft_shown; then
    say "#   run 2e: no Draft on screen for thread-t1: ${why:-$(pill_text)}"
  elif ! until_n 30 bubble_up; then
    say "#   run 2e: no bubble window of the app on screen in 30 s (draft)"
  else
    hyper_at=$(bubble_centre "$work/windows.tsv" "$pid")
    for way in draft returned; do
      d="$outside_ways/$way"
      front
      if ! until_n 10 draft_shown; then
        say "#   run 2e: no Draft on screen before the click on Hyper ($way)"
        break
      fi
      if click_hyper "run 2e" && until_n 10 panel_read && until_n 5 parked_is true; then
        cp "$work/panel/tree.jsonl" "$d/opened.jsonl"
        click_outside "$d"
        until_n 10 draft_shown && until_n 5 parked_is false && echo yes > "$d/back"
      fi
    done
    # #1251: Draft picked while Hyper glides home and the panel has not followed yet.
    d="$draft_follows"
    for ((n = 1; n <= DRAFT_ROUNDS; n++)); do
      clear_pill
      front
      # shellcheck disable=SC2086 # Hyper's "x y"
      "$gesture" drag $hyper_at $((${hyper_at%% *} - DRAFT_FAR_PT)) "${hyper_at#* }" 1 > "$d/$n-drag.txt" 2>&1 || true
      if until_n 10 hyper_rests; then hyper_at=$rest; fi
      if click_hyper "run 2e" && until_n 10 panel_read && mail=$(panel_row "$work/panel/tree.jsonl" mail); then
        cp "$work/panel/tree.jsonl" "$d/$n-panel.jsonl"
        from=$(panel_log_count)
        invoke reset bubble_reset_position '{}'
        panel_intent "$mail" draft || say "#   run 2e: Draft reached no panel (round $n)"
        until_n 20 draft_shown || say "#   run 2e: no Draft on screen (round $n)"
        if until_n 10 hyper_rests; then hyper_at=$rest; echo "$rest" > "$d/$n-hyper.txt"; fi
        panel_log_since "$from" > "$d/$n-log.json"
        # Kept to look at, not judged: where the window server has the windows.
        rw list > "$d/$n-windows.tsv" 2> /dev/null || true
      else
        say "#   run 2e: no panel with a mail row to pick Draft on (round $n)"
      fi
    done
  fi
  stop
elif [ -n "${RIG_READER:-}" ]; then
  stop
  say "#   run 2e: the rig build's driver did not answer in 60 s (draft)"
fi
# #1498, a start of its own: the app is asked to quit while a dictation is still being written, and
# its end takes 6 s (`exit_ms`), so the words are ready before it is over. Then a second start on
# the same data, for what History has.
ending="$work/ending"
mkdir -p "$ending"
data_dir="$ending/data"
ending_scenario="data_dir = \"$data_dir\"
logs_dir = \"$ending/logs\"
exit_ms = 6000
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 2500
[cleanup]
text = \"$cleaned\""
if HYPERME_NO_WALKTHROUGH=1 start_app ending "$ending_scenario"; then
  sleep "$SETTLED_S" # #1221
  front
  fx "clear"
  printf 'rig-live ending %s' "$RANDOM$RANDOM" | pbcopy
  pbpaste > "$ending/clip-before.txt" 2> /dev/null
  rig_post /rig/press > "$ending/press.json"
  # The key is held for 1.6 s and the words take 2.5 s more.
  sleep 2.2
  pbpaste > "$ending/at-quit.txt" 2> /dev/null
  fx "quit-app $pid"
  for _ in $(seq 300); do
    if gone; then break; fi
    if [ "$(pbpaste 2> /dev/null)" = "$cleaned" ]; then : > "$ending/seen"; fi
    sleep 0.05
  done
  pbpaste > "$ending/clip-after.txt" 2> /dev/null
  fx "value $ending/value.txt"
  if gone; then
    wait "$pid"
    echo "$?" > "$ending/code.txt"
    pid=""
    session=""
  fi
  sql "SELECT outcome || ' ' || coalesce((SELECT json_extract(fields, '\$.error_kind') FROM span WHERE trace_id = trace.id AND parent IS NULL LIMIT 1), '') FROM trace WHERE kind = 'dictation' ORDER BY id DESC LIMIT 1" > "$ending/outcome.txt"
  stop
  if HYPERME_NO_WALKTHROUGH=1 start_app ending-again "$ending_scenario"; then
    # Its sound counts when it holds more than the WAV's header: with that, History offers Retry.
    # shellcheck disable=SC2329 # called through until_n
    ended_row() {
      sql "SELECT state || CASE WHEN audio_bytes > 44 THEN ' with sound' ELSE ' without sound' END FROM dictations ORDER BY id DESC LIMIT 1" > "$ending/state.txt"
      grep -q '^failed' "$ending/state.txt"
    }
    until_n 10 ended_row || true
  else
    say "#   run 2e: the second start on the ended app's data did not answer in 60 s"
  fi
else
  say "#   run 2e: the rig build's driver did not answer in 60 s (ending)"
fi
stop
data_dir=""
fx "clear"
report_check panel_focus_stays panel_focus_stays_verdict "$ask_box/focus"
report_check panel_keys_release panel_keys_release_verdict "$ask_box/release"
report_check panel_remind_keys panel_remind_keys_verdict "$ask_box/remind"
report_check panel_ask_box_cursor panel_ask_box_cursor_verdict "$ask_box/box"
report_check panel_esc_gives_the_keyboard_back panel_esc_back_verdict "$ask_box/escape"
report_check panel_shortcut_is_held panel_shortcut_held_verdict "$ask_box"
report_check panel_click_outside panel_click_outside_verdict "$ask_box/outside"
report_check panel_click_outside_every_way panel_outside_ways_verdict "$outside_ways"
report_check panel_draft_follows_hyper draft_follows_verdict "$draft_follows"
report_check panel_closes_and_opens_again panel_again_verdict "$ask_box/again"
report_check panel_dictation_pastes panel_dictation_pastes_verdict "$ask_box/paste" "$cleaned"
report_check panel_dictation_pastes_while_busy panel_busy_paste_verdict "$ask_box/busy" "$cleaned"
report_check panel_key_holds_the_paste panel_key_holds_paste_verdict "$ask_box/key" "$ask_box/paste"
report_check busy_app_gets_the_dictation busy_app_paste_verdict "$ask_box/late" "$cleaned"
report_check a_copy_after_a_dictation_is_kept copy_kept_verdict "$ask_box/copied"
report_check quitting_puts_the_clipboard_back quit_restores_clipboard_verdict "$ask_box/quit"
report_check ending_pastes_nothing ending_pastes_nothing_verdict "$ending" "$cleaned"

# --- Run 2j: an alert and the keys of the app in front (spec 1291 slice 2c, AC-7, AC-35, R-13) -----

# A start of its own, no Google account, the fixture in front, every ↵ and Esc real (HID). Who is at
# the Mac is told by the rig (`/rig/presence/`), as is the time (`/rig/clock/`). The alerts are
# meetings, so an ↵ one takes is a link opened (`/rig/opened`) and never a window over the fixture.
#   first/      nobody there: ↵ and Esc reach the fixture and the alert stays (alone); told that a key
#               came first, ↵ still does (keyed); another alert, told the pointer came first, takes ↵
#   dictation/  a time to join during a dictation: its words are pasted, ↵ reaches the fixture and
#               the alert stays (after); 40 s later another alert takes ↵
#   later/      Later on the alert of a to-do (AC-20, R-24): a digit before ⌘K reaches the fixture
#               (before); ⌘K is the alert's (opened), then a letter and a digit are the fixture's
#               (letter); on another alert ⌘K, Esc, ⌘K and 2 are the alert's (taken)
#   pick/       the same with the mouse: ⌘K, then a click on a choice puts the to-do off
#   elsewhere/  ⌘K, then a click in the fixture's field closes the choices and reaches the field
#   pointer/    the Done card of a put-off (#1361): with the pointer moved onto it, it is up 13 s later,
#               its line stopped, and ⌘Z is the fixture's; the pointer off, it leaves. Another one, that
#               rises under a pointer that rests there, leaves in its 10 s
#   undo/       a Done card that holds ⌘Z, then a dictation (#1361, AC-5): ⌘Z after it is the fixture's
alert_keys="$work/alert-keys"
mkdir -p "$alert_keys"/{first,dictation,later,pick,elsewhere,pointer,undo}
data_dir="$work/alert-keys/data"
# alert_press <folder> <moment> <key…>: those real keys, the fixture's log of them and the alert's
# words after them. 3 s first and last: a card that rises as somebody types holds no keys.
alert_press() {
  local d=$1 n=$2 from k
  shift 2
  sleep 3
  from=$(wc -l < "$flog")
  for k in "$@"; do
    "$gesture" key "$k" hid
    sleep 1
  done
  up_now "$title" > "$d/$n.txt"
  tail -n +$((from + 1)) "$flog" | grep '^keydown ' > "$d/$n-keys.txt" || true
  sleep 3
}
# page_point <script expression>: the global point at the middle of that element of the pill's page,
# which fills its window (no title strip).
page_point() {
  local list="$work/choice-windows.tsv" number at
  rw list > "$list" 2> /dev/null
  number=$(panel_window "$list" "$pid") || return 1
  at=$(js pill "const b = $1?.getBoundingClientRect(); return b ? [b.left + b.width / 2, b.top + b.height / 2].join(' ') : ''" | jq -r '. // empty')
  [ -n "$at" ] || return 1
  awk -F'\t' -v n="$number" -v at="$at" '$1 == n { split(at, p, " "); printf "%d %d\n", $6 + p[1], $7 + p[2] }' "$list"
}
# choice_point <words>: the same, of that choice of Later.
choice_point() { page_point "[...document.querySelectorAll('.task.pick')].find((b) => b.innerText.includes('$1'))"; }
# done_by_keys <due s> <title>: that to-do's alert, put off by a real ⌘K and 2; fails with no Done card.
done_by_keys() {
  alert_at "$1" "$2"
  sleep 3
  "$gesture" key cmd_k hid
  sleep 1
  "$gesture" key 2 hid
  until_n 5 later_done || { say "#   run 2j: no Done card after ⌘K and 2 on $2: $(pill_text | tr '\n' ' ')"; return 1; }
}
# shellcheck disable=SC2329 # called through until_n
later_done_gone() { ! later_done; }
# shellcheck disable=SC2329 # called through until_n
one_more_done() { [ "$(done_count)" -gt "$count" ]; }
if HYPERME_NO_WALKTHROUGH=1 start_app alert-keys "data_dir = \"$data_dir\"
logs_dir = \"$work/alert-keys/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\""; then
  # shellcheck disable=SC2034 # read by the lib's alert_now
  alert_ahead=0
  sleep "$SETTLED_S" # #1221
  alert_begin
  "$gesture" move 5 5
  start=$(alert_due 5)
  said=$(for n in 0 1 2 3; do alert_meeting "Call $n" $((start + n * 900)); done)
  if [ -n "$said" ]; then say "#   run 2j: $said"; fi

  # AC-7: the first key of somebody who comes back.
  d="$alert_keys/first"
  echo yes > "$d/started"
  title="Call 0"
  front
  presence nobody
  alert_at $((start - 118)) "$title"
  alert_press "$d" alone return escape
  presence key
  # The room is looked at every 10 s.
  sleep 12
  alert_press "$d" keyed return
  links_opened "$title" > "$d/early"
  clear_pill
  title="Call 1"
  presence nobody
  alert_at $((start + 782)) "$title"
  presence pointer
  sleep 12
  alert_press "$d" taken return
  links_opened "$title" > "$d/joined"
  clear_pill

  # AC-35: the ↵ that sends what was dictated.
  d="$alert_keys/dictation"
  echo yes > "$d/started"
  title="Call 2"
  front
  fx "clear"
  alert_go $((start + 1679))
  rig_post /rig/press > "$d/press.json"
  until_n 45 alert_up "$title" || say "#   run 2j: no alert 45 s after the press"
  until_n 5 newest_traced || say "#   run 2j: the dictation's trace was not written 5 s after the alert"
  outcome_of_newest > "$d/outcome.txt" 2>&1 || true
  alert_press "$d" after return
  links_opened "$title" > "$d/early"
  clear_pill
  sleep 40
  title="Call 3"
  alert_at $((start + 2582)) "$title"
  alert_press "$d" taken return
  links_opened "$title" > "$d/joined"
  clear_pill

  # AC-20: Later on the alert, and its digits; then a click on a choice, and one elsewhere.
  d="$alert_keys/later"
  front
  at=$(alert_due 3)
  said=$(for n in 0 1 2 3 4 5 6 7; do alert_put_off "Task $n" $((at + n * 300)); done)
  if [ -n "$said" ]; then
    say "#   run 2j: $said"
  else
    echo yes | tee "$d/started" "$alert_keys/pick/started" "$alert_keys/pointer/started" "$alert_keys/undo/started" > "$alert_keys/elsewhere/started"
  fi
  title="Task 0"
  alert_at $((at + 2)) "$title"
  alert_press "$d" before 2
  clear_pill
  title="Task 1"
  alert_at $((at + 302)) "$title"
  # The choices stay for 15 s: the letter comes about 7 s after ⌘K.
  alert_press "$d" opened cmd_k
  alert_press "$d" letter a 2
  if remind_is "$title" $((at + 300)); then echo yes > "$d/kept"; fi
  clear_pill
  title="Task 2"
  alert_at $((at + 602)) "$title"
  from=$(alert_now)
  alert_press "$d" taken cmd_k escape cmd_k 2
  put_off_by=$(remind_at "$title")
  if is_number "$put_off_by"; then echo $((put_off_by - from)) > "$d/moved"; fi
  clear_pill
  d="$alert_keys/pick"
  title="Task 3"
  alert_at $((at + 902)) "$title"
  from=$(alert_now)
  alert_press "$d" opened cmd_k
  if point=$(choice_point "In 1 hour"); then
    # shellcheck disable=SC2086 # the point's "x y"
    "$gesture" click $point
  else
    missed_click "run 2j: no point for the choice In 1 hour"
  fi
  until_n 10 remind_is_not "$title" $((at + 900)) || say "#   run 2j: $title not put off 10 s after the click"
  fixture_state "$d" after
  put_off_by=$(remind_at "$title")
  if is_number "$put_off_by"; then echo $((put_off_by - from)) > "$d/moved"; fi
  clear_pill
  # The field has at least the letter and the digits of above: a click inside them moves the caret.
  d="$alert_keys/elsewhere"
  title="Task 4"
  fx "select 0 0"
  alert_at $((at + 1202)) "$title"
  alert_press "$d" opened cmd_k
  fixture_state "$d" before
  # Inside the text, not at its left edge, where the caret already is.
  click_beside "$d/clicked" 44
  # Well before the 15 s that close the choices by themselves, which leave the alert its keys.
  up_now "$title" > "$d/after.txt"
  fixture_state "$d" after
  if remind_is "$title" $((at + 1200)); then echo yes > "$d/kept"; fi
  clear_pill
  # #1361, AC-3, AC-4, AC-4a: the pointer on the Done card.
  d="$alert_keys/pointer"
  title="Task 5"
  "$gesture" move 5 5
  if done_by_keys $((at + 1502)) "$title" && point=$(page_point "document.querySelector('#card h1')"); then
    put_off_by=$(remind_at "$title")
    if until_n 3 keys_on_card; then echo yes > "$d/held"; fi
    # shellcheck disable=SC2086 # the point's "x y"
    "$gesture" move $point
    sleep 13
    pill_text > "$d/on.txt"
    if line_stopped; then echo yes > "$d/stopped"; fi
    from=$(wc -l < "$flog")
    "$gesture" key cmd_z hid
    sleep 1
    tail -n +$((from + 1)) "$flog" | grep '^keydown ' > "$d/on-keys.txt" || true
    if remind_is "$title" "$put_off_by"; then echo yes > "$d/kept"; fi
    if later_done; then echo yes > "$d/up"; fi
    "$gesture" move 5 5
    if until_n 15 later_done_gone; then echo yes > "$d/left"; fi
    clear_pill
    title="Task 6"
    # shellcheck disable=SC2086 # the point's "x y"
    "$gesture" move $point
    if done_by_keys $((at + 1802)) "$title"; then
      from=$(date +%s)
      # The pointer is on this card too: its title is where the first one's was, give or take the
      # width of another time.
      second=$(page_point "document.querySelector('#card h1')")
      until_n 30 later_done_gone || true
      if echo "$second $point" | awk 'NF == 4 && ($1 - $3) ^ 2 <= 100 && ($2 - $4) ^ 2 <= 100 { ok = 1 } END { exit !ok }'; then
        echo $(($(date +%s) - from)) > "$d/still"
      else
        say "#   run 2j: the second Done card's title is at '$second', the pointer at $point"
      fi
    fi
  else
    say "#   run 2j: no Done card, or no point on it"
  fi
  "$gesture" move 5 5
  clear_pill
  # #1361, AC-5: ⌘Z after a dictation.
  d="$alert_keys/undo"
  title="Task 7"
  front
  if done_by_keys $((at + 2102)) "$title"; then
    put_off_by=$(remind_at "$title")
    if until_n 3 keys_on_card; then echo yes > "$d/held"; fi
    count=$(done_count)
    rig_post /rig/press > "$d/press.json"
    until_n 20 one_more_done || say "#   run 2j: no dictation 20 s after the press"
    sleep 3
    if keys_on_card; then echo yes > "$d/shown"; fi
    from=$(wc -l < "$flog")
    "$gesture" key cmd_z hid
    sleep 1
    tail -n +$((from + 1)) "$flog" | grep '^keydown ' > "$d/after-keys.txt" || true
    if later_done; then echo yes > "$d/up"; fi
    if remind_is "$title" "$put_off_by"; then echo yes > "$d/kept"; fi
    until_n 5 newest_traced || say "#   run 2j: the dictation's trace was not written"
    outcome_of_newest > "$d/outcome.txt" 2>&1 || true
  fi
  clear_pill
  stop
else
  stop
  say "#   run 2j: the rig build's driver did not answer in 60 s"
fi
data_dir=""
fx "clear"
report_check first_key_goes_to_the_app first_key_verdict "$alert_keys/first"
report_check enter_after_a_dictation_goes_to_the_app enter_after_dictation_verdict "$alert_keys/dictation"
report_check digits_reach_the_app later_digits_verdict "$alert_keys/later"
report_check click_on_a_choice_puts_off later_pick_verdict "$alert_keys/pick"
report_check click_elsewhere_closes_the_choices later_elsewhere_verdict "$alert_keys/elsewhere"
report_check pointer_holds_the_done_card done_card_held_verdict "$alert_keys/pointer"
report_check undo_key_after_a_dictation_goes_to_the_app undo_after_dictation_verdict "$alert_keys/undo"

# --- Run 2l: a meeting's card, its red sign and the app in front (spec 1293, AC-4, AC-5) ----------

# Two starts, the fixture in front, every ↵, Esc and click real (HID). The streams are the rig's made-up
# ones and nobody speaks: what is seen here is macOS's keys, windows and focus.
#   card/  Transcribe? as ↵ is pressed again and again (typed); right after a dictation (dictated); one
#          that comes by itself for a call in Brave with nobody at the Mac, and the ↵ of who comes back
#          (returned); one that may take ↵ (yes); and "Call ended" (ended)
#   sign/  the sign and the red icon with Hyper hidden, over the fixture and over it in full screen
meet_dir="$work/meeting"
# The end-to-end run's helpers click the sign through this one.
RIG_GESTURE=$gesture
mkdir -p "$meet_dir"/{card,sign}
# meet_keys <folder> <moment> <key…>: those real keys between two looks at the app, and the fixture's log.
meet_keys() {
  local d=$1 n=$2 from k sent=0
  shift 2
  from=$(wc -l < "$flog")
  meet_keep "$d" "$n-before"
  for k in "$@"; do
    if "$gesture" key "$k" hid; then sent=$((sent + 1)); else missed_click "$n: the key $k was not sent"; fi
    sleep 1
  done
  echo "$sent" > "$d/$n-sent"
  sleep 1
  meet_keep "$d" "$n-after"
  tail -n +$((from + 1)) "$flog" | grep '^keydown ' > "$d/$n-keys.txt" || true
}
# shellcheck disable=SC2329 # called through until_n
meet_no_card() { meet_is '.card == null'; }
meet_scenario() { # <name> [more]
  echo "data_dir = \"$meet_dir/$1/data\"
logs_dir = \"$meet_dir/$1/logs\"
meetings = true
${2:-}
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\""
}

data_dir="$meet_dir/card/data"
front
if HYPERME_NO_WALKTHROUGH=1 start_app meeting-card "$(meet_scenario card)"; then
  d="$meet_dir/card"
  echo yes > "$d/started"
  sleep "$SETTLED_S" # #1221
  no_start_card 2l
  "$gesture" move 5 5
  front

  # As it rises: ↵ from before "Start meeting" until 2 s after the card is up. Two in a row are never
  # 500 ms apart, which is when the app takes the typing as over.
  from=$(wc -l < "$flog")
  : > "$d/typing"
  ( while [ -e "$d/typing" ]; do "$gesture" key return hid && now_ms; done > "$d/typed-list" ) &
  typist=$!
  sleep 1
  meet start > /dev/null || say "#   run 2l: Start meeting was refused"
  until_n 10 meet_card_up || say "#   run 2l: no card while ↵ is pressed"
  meet_keep "$d" typed-before
  sleep 2
  rm -f "$d/typing"
  wait "$typist" || true
  grep -c . "$d/typed-list" > "$d/typed-sent" || true
  say "#   run 2l: ↵ sent $(cat "$d/typed-sent") times, $(awk 'NR > 1 && $1 - last > most { most = $1 - last } { last = $1 } END { print most + 0 }' "$d/typed-list") ms apart at most"
  sleep 1
  meet_keep "$d" typed-after
  tail -n +$((from + 1)) "$flog" | grep '^keydown ' > "$d/typed-keys.txt" || true
  clear_pill
  until_n 5 meet_no_card || say "#   run 2l: the first card did not close"

  # Right after a dictation, into the same field.
  front
  fx "clear"
  done_before=$(done_count)
  rig_post /rig/press > "$d/press.json"
  # shellcheck disable=SC2329 # called through until_n
  meet_dictated() { [ "$(done_count)" -gt "${done_before:-0}" ] 2> /dev/null && newest_traced; }
  until_n 20 meet_dictated || say "#   run 2l: no dictation 20 s after the press"
  outcome_of_newest > "$d/outcome.txt" 2>&1 || true
  meet start > /dev/null || say "#   run 2l: Start meeting was refused after the dictation"
  until_n 10 meet_card_up || say "#   run 2l: no card after the dictation"
  sleep 2
  meet_keys "$d" dictated return
  clear_pill
  until_n 5 meet_no_card || say "#   run 2l: the second card did not close"

  # Nobody at the Mac, a call in Brave, and the ↵ of who comes back.
  presence nobody || say "#   run 2l: the rig did not say that nobody is there"
  meet call "$MEET_BRAVE" > /dev/null
  until_n 15 meet_card_up || say "#   run 2l: a call in Brave brings no card"
  sleep 2
  presence key || say "#   run 2l: the rig did not say that somebody is back"
  meet_keys "$d" returned return
  meet hang-up "$MEET_BRAVE" > /dev/null
  clear_pill
  until_n 5 meet_no_card || say "#   run 2l: the third card did not close"

  # A card that may take ↵: 40 s after the dictation, nothing typed as it rises. In a call, to hang up.
  sleep 25
  meet call > /dev/null
  meet start > /dev/null || say "#   run 2l: Start meeting was refused for the yes"
  until_n 10 meet_card_up || say "#   run 2l: no card for the yes"
  sleep 2
  meet_keys "$d" yes return
  sleep 3
  meet hang-up > /dev/null
  until_n 8 meet_is '.card == "CallEnded"' || say "#   run 2l: no Call ended after the hang-up"
  meet_keys "$d" ended return escape
  until_n 40 meet_closed || say "#   run 2l: the meeting is open 40 s after the keys"
  meet_keep "$d" ended-closed
else
  say "#   run 2l: the rig build's driver did not answer in 60 s"
fi
stop
report_check meeting_card_takes_no_stray_return meeting_return_verdict "$meet_dir/card"

data_dir="$meet_dir/sign/data"
front
if [ -n "${RIG_READER:-}" ] && HYPERME_NO_WALKTHROUGH=1 start_app meeting-sign "$(meet_scenario sign "hide_hyper = true")"; then
  d="$meet_dir/sign"
  echo yes > "$d/started"
  sleep "$SETTLED_S" # #1221
  no_start_card 2l
  "$gesture" move 5 5
  front
  if meet_sign_gone; then echo yes > "$d/sign-none"; fi
  until_n 5 meet_icon icon-before || say "#   run 2l: no picture of the menu-bar icon"
  # The sign with its window's place in the list, front to back, before the fixture's.
  # shellcheck disable=SC2329 # called through until_n
  sign_over() {
    local sign
    meet_sign_up || return 1
    sign=$(meet_sign_row | cut -d' ' -f1)
    awk -F'\t' -v s="$sign" -v f="$fixture_pid" '$1 == s && $5 == 1 { over = NR } $2 == f && $5 == 1 && !app { app = NR } END { exit !(over && app && over < app) }' "$work/panel/meet-windows.tsv"
  }
  # sign_seen <moment>: the sign, the icon, the focus, a real click on the sign and a real Esc.
  sign_seen() {
    local n=$1 x y w h from
    meet_keep "$d" "$n"
    if until_n 5 sign_over; then
      echo yes > "$d/$n-over"
      read -r _ x y w h <<< "$(meet_sign_row)"
      # The screen itself, so what covers the sign is in the picture.
      screencapture -x -R"$x,$y,$w,$h" "$d/$n.png" 2> /dev/null && rw reds "$d/$n.png" > "$d/$n-reds" 2> /dev/null
    fi
    fixture_state "$d" "$n"
    # In full screen the menu bar comes down for a pointer at the top.
    "$gesture" move 400 0
    sleep 2
    if until_n 5 meet_icon_red icon-before; then echo red > "$d/$n-icon"; fi
    cp "$work/panel/icon-now.png" "$d/$n-icon.png" 2> /dev/null || true
    "$gesture" move 5 400
    sleep 1
    if meet_sign_open Stop; then echo yes > "$d/$n-opened"; else missed_click "run 2l: the sign did not open ($n)"; fi
    fixture_state "$d" "$n-clicked"
    from=$(wc -l < "$flog")
    "$gesture" key escape hid || missed_click "run 2l: Esc was not sent ($n)"
    sleep 2
    tail -n +$((from + 1)) "$flog" | grep '^keydown ' > "$d/$n-keys.txt" || true
    meet_keep "$d" "$n-after"
    # Closed again, as it was, for the next time. Open it is larger and elsewhere, so by a new list:
    # by the old one the click missed it, and the next opened nothing (run 52349448283).
    if meet_sign_up && read -r _ x y w h <<< "$(meet_sign_row)"; then "$gesture" click $((x + w / 2)) $((y + 8)); fi
    until_n 5 meet_sign_closed || missed_click "run 2l: the sign did not close ($n)"
  }
  if id=$(meet_begin) && [ -n "$id" ]; then
    front
    rw list > "$work/windows.tsv" 2> /dev/null
    there=0
    bubble_centre "$work/windows.tsv" "$pid" > /dev/null || there=$?
    if [ -s "$work/windows.tsv" ] && [ "$there" = 1 ]; then echo hidden > "$d/hyper"; fi
    task_db "SELECT started_ms FROM meeting" > "$d/started-ms"
    sign_seen window
    front
    from=$(wc -l < "$flog")
    fx "fullscreen on"
    # shellcheck disable=SC2329 # called through until_n
    fixture_fills() { tail -n +$((from + 1)) "$flog" | grep -x fullscreen > "$d/fullscreen.txt"; }
    until_n 10 fixture_fills || say "#   run 2l: the fixture is not in full screen after 10 s"
    sleep 2
    fx "focus text"
    sign_seen full
    from=$(wc -l < "$flog")
    fx "fullscreen off"
    # shellcheck disable=SC2329 # called through until_n
    fixture_back() { grep -qx windowed <<< "$(tail -n +$((from + 1)) "$flog")"; }
    until_n 10 fixture_back || say "#   run 2l: the fixture is still in full screen 10 s later"
    sleep 2
    invoke meet_sign_end meetings_stop "{\"id\":\"$id\",\"asks\":false}"
    until_n 10 meet_closed || say "#   run 2l: Stop did not close the meeting"
    meet_keep "$d" end
    if until_n 5 meet_sign_gone; then echo yes > "$d/sign-gone"; fi
    if until_n 5 meet_icon_as icon-before; then echo yes > "$d/icon-gone"; fi
  else
    say "#   run 2l: no meeting began: $(rig_get /rig/meeting)"
  fi
else
  say "#   run 2l: no accessibility reader, or the rig build's driver did not answer in 60 s"
fi
stop
say_unseen 2l "$meet_dir/sign/logs/warnings.log" "$meet_dir/sign/started-ms"
report_check recording_sign_is_always_there recording_sign_verdict "$meet_dir/sign"
unset RIG_GESTURE
data_dir=""

# --- An Enter as a card rises (owner, 31 December 2026) ------------------------------------------

# docs/UX.md, "keys until you type", in a start of its own: an event asked for by its words, its card
# up by itself, and a real Return in its first half second, then one after it.
early_dir="$work/early-enter"
data_dir="$early_dir/data"
mkdir -p "$early_dir"
early=""
early_click=""
late=""
early_one=""
late_one=""
# card_rises <key's selector> <words> [title]: asks for that, or with no words presses the dictation key, and
# prints when its card, the one with that title, first said its keys (Unix ms, the page's own clock), or
# nothing. Looked for without a pause, since half a second is all there is.
card_rises() {
  local at until
  clear_pill
  js pill "window.__risen = 0;
    const look = () => { if (!window.__risen && document.querySelector('$1') && document.getElementById('card').textContent.includes('${3:-}')) window.__risen = Date.now(); };
    window.__look?.disconnect();
    window.__look = new MutationObserver(look);
    window.__look.observe(document.body, {subtree: true, childList: true, characterData: true, attributes: true});
    return true" > /dev/null
  if [ -n "$2" ]; then invoke event sheet_ask "{\"thread\":null,\"text\":\"$2\"}"; else rig_post /rig/press > /dev/null; fi
  until=$((SECONDS + 20))
  while [ "$SECONDS" -lt "$until" ]; do
    at=$(js pill "return window.__risen || 0")
    if [ "${at:-0}" != 0 ]; then echo "$at"; return; fi
  done
}
# The agent's written answer comes first, with a card that names the event and has a key too: `.question` is only on
# that one, so it is never taken for the event's.
# event_return <wait s> [words] [title]: the card of an event, the wait and a real Return: how long after the card's keys the Return went
# down at the latest (ms), what the card says then, the Returns the fixture got and the events the calendar got.
event_return() {
  local risen sent before from says=other
  before=$(google_writes)
  from=$(wc -l < "$flog")
  risen=$(card_rises "#card:not(:has(.question)) button.main kbd" "${2-Hyper, put the offsite on my calendar tomorrow at one}" "${3:-}")
  if [ -z "$risen" ]; then say "#   early-enter: no card with its keys: $(pill_text)" >&2; return; fi
  sleep "$1"
  "$gesture" key return hid
  sent=$(($(now_ms) - 120)) # The helper ends 120 ms after its key-down, at the least.
  sleep 2
  if [ "$1" != 0 ]; then until_n 10 page_has pill "Added" || true; fi
  if page_has pill "Click to confirm"; then says=click; elif page_has pill "Added"; then says=added; fi
  echo "$((sent - risen)) $says $(tail -n +$((from + 1)) "$flog" | grep -c '^keydown code=36$') $(($(google_writes) - before))"
}
# number_one <wait s>: the card of a to-do, which offers 1, the wait and a real 1: when it went down, as above,
# what the card says then and the 1s the fixture got.
number_one() {
  local risen sent from says=other
  from=$(wc -l < "$flog")
  risen=$(card_rises "#card:has(button.pick) .keys kbd" "Hyper, recuerda llamar a Ana el jueves")
  if [ -z "$risen" ]; then say "#   early-enter: no to-do's card with its keys: $(pill_text)" >&2; return; fi
  sleep "$1"
  "$gesture" key 1 hid
  sent=$(($(now_ms) - 120))
  sleep 2
  if page_has pill "Remember it instead" && page_has pill "Click to confirm"; then says=click; elif page_has pill "Who or what is"; then says=chosen; fi
  echo "$((sent - risen)) $says $(tail -n +$((from + 1)) "$flog" | grep -c '^keydown code=18$')"
}
front
if HYPERME_NO_WALKTHROUGH=1 start_app early-enter "data_dir = \"$data_dir\"
logs_dir = \"$early_dir/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
[[commands]]
when = \"the offsite\"
tool = \"create_event\"
arguments = '{\"title\":\"The offsite\",\"when\":\"tomorrow at one\",\"when_iso\":\"$(date -v+1d +%F)T13:00\"}'
[[commands]]
when = \"llamar a Ana el jueves\"
tool = \"remember\"
arguments = '{\"sentence\":\"llamar a Ana el jueves\",\"about\":{\"said\":\"Ana\"},\"kind\":\"event\",\"sensitive\":false}'
[[commands]]
when = \"llamar a Ana el jueves\"
tool = \"add_tasks\"
arguments = '{\"tasks\":[{\"title\":\"llamar a Ana\",\"day\":\"el jueves\"}]}'
[google]
seed = \"$root/rig/google/two-threads.toml\"
[[google.accounts]]
label = \"rig\"
features = [\"calendar\"]"; then
  sleep "$SETTLED_S" # #1221
  front
  # A Return this run was too slow to send in time proves nothing: asked again, six times at most.
  for _ in 1 2 3 4 5 6; do
    sleep 1
    early=$(event_return 0)
    if [ -n "$early" ] && [ "${early%% *}" -le "$EARLY_ENTER_MS" ]; then break; fi
    say "#   early-enter: not in time: '$early'"
  done
  # The card it left is still there, and a real click on its button confirms it.
  before=$(google_writes)
  if point=$(page_point "document.querySelector('#card button.main')"); then
    # shellcheck disable=SC2086 # the point's "x y"
    "$gesture" click $point
    sleep 2
    early_click=$(($(google_writes) - before))
  else
    missed_click "early-enter: no point for the card's button"
  fi
  front
  sleep 1
  late=$(event_return 1)
  for _ in 1 2 3 4 5 6; do
    sleep 1
    early_one=$(number_one 0)
    if [ -n "$early_one" ] && [ "${early_one%% *}" -le "$EARLY_ENTER_MS" ]; then break; fi
    say "#   early-enter: not in time: '$early_one'"
  done
  sleep 1
  late_one=$(number_one 1)
  clear_pill
else
  say "#   early-enter: the rig build's driver did not answer in 60 s"
fi
stop
report_check early_enter_goes_to_the_app early_enter_verdict "$early" "$early_click" "$late"
report_check early_number_goes_to_the_app early_number_verdict "$early_one" "$late_one"
data_dir=""

# --- Run 2k: the question card and real keys (spec 507 slice 7, AC-33, AC-34, AC-75) -------------

# A start of its own: Gmail's stand-in with one mail, the stand-in for Claude Code, the fixture in
# front. A deep draft asks one question (several answers) and then for a tool nobody listed. Then a real
# Esc on a running card and on a question's (AC-46, R-20, R-27a, R-31a, R-45), each with a folder of its own.
ask_keys="$work/ask-keys"
data_dir="$work/ask-keys/data"
mkdir -p "$ask_keys" "$work/deep"
deep_set_up "$work/deep" "$(dirname "$binary")" || echo "no stand-in for Claude Code beside the app" > "$ask_keys/why.txt"
if HYPERME_NO_WALKTHROUGH=1 start_app ask-keys "data_dir = \"$data_dir\"
logs_dir = \"$work/ask-keys/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
[google]
seed = \"$root/rig/google/two-threads.toml\"
[[google.accounts]]
label = \"rig\"
features = [\"gmail\", \"gmail.drafts\", \"calendar\"]"; then
  sleep "$SETTLED_S" # #1221
  draft_words=$cleaned
  # ask_at <moment>: the fixture's state and what the agent has been told, by then.
  ask_at() {
    local tag="$1-$RANDOM"
    fx "state $tag"
    sleep 1
    grep "^state $tag " "$flog" | tail -1 > "$ask_keys/$1.state"
    cp "$(deep_agent)/told" "$ask_keys/told-$1.txt" 2> /dev/null || : > "$ask_keys/told-$1.txt"
  }
  # ask_real_click <name>: a real click on the card's title.
  ask_real_click() {
    local window at
    rw list > "$ask_keys/windows.tsv" 2> /dev/null
    window=$(panel_window "$ask_keys/windows.tsv" "$pid") || { echo "no one window of the card" > "$ask_keys/$1"; missed_click "run 2i: no one window of the question card ($1)"; return; }
    at=$(js pill "const r = document.querySelector('#draft-panel .title').getBoundingClientRect();
      return Math.round(r.x + r.width / 2) + ' ' + Math.round(r.y + r.height / 2)" | jq -r '. // empty')
    at=$(awk -F'\t' -v id="$window" -v at="$at" '$1 == id { split(at, p, " "); print int($6 + p[1]), int($7 + p[2]) }' "$ask_keys/windows.tsv")
    # shellcheck disable=SC2086 # the title's "x y"
    "$gesture" click $at
    if until_n 5 ask_held; then echo yes > "$ask_keys/$1"; else echo "a click at $at" > "$ask_keys/$1"; fi
  }
  # esc_check <check>: it, with the fixture in front, and what the fixture received meanwhile.
  esc_check() {
    local d="$ask_keys/$1" from
    mkdir -p "$d"
    front
    from=$(wc -l < "$flog")
    "$1" > "$d/why.txt"
    # As the end to end run's `report`: no call the stand-in for Google forbids, either.
    if ! grep -q . "$d/why.txt" && [ -n "$(forbidden_lines)" ]; then
      echo "the stand-in recorded a forbidden call: $(forbidden_lines | head -1)" > "$d/why.txt"
    fi
    sleep 0.5
    if [ -r "$flog" ]; then tail -n +$((from + 1)) "$flog" | grep '^keydown ' > "$d/keys.txt" || true; fi
    : > "$d/ran"
    deep_clear
  }
  if ! deep_on; then
    echo "the deep task could not be set up: no [deep_runs] in the config" > "$ask_keys/why.txt"
  else
    front
    ask_at start
    ask_why=$(deep_asks "$(jq -cn --argjson q "$(questions "$(question "Which day suits you?" true Monday Friday)")" \
      --argjson l "$(looks '{"query":"slide sizes"}')" '$q + $l')")
    ask_why="${ask_why:-$(ask_up "Which day suits you?")}"
    if [ -n "$ask_why" ]; then
      echo "$ask_why" > "$ask_keys/why.txt"
    else
      : > "$ask_keys/asked"
      sleep 1
      "$gesture" type 2a hid
      sleep 1
      ask_at unclicked
      ask_real_click clicked-1
      sleep 1
      "$gesture" type 12 hid
      sleep 1
      "$gesture" key return hid
      until_n 10 page_has pill "slide sizes"
      ask_at answered
      "$gesture" key a hid
      sleep 1
      ask_at next
      ask_real_click clicked-2
      # A click back into the fixture: the card lets go, and the letter is the fixture's.
      click_beside "$ask_keys/clicked-back" 4
      ask_at back
      "$gesture" type a hid
      sleep 1
      ask_at left
      ask_real_click clicked-3
      sleep 1
      "$gesture" key a hid
      until_n 10 deep_told_has 2 "true"
      sleep 1
      "$gesture" key a hid
      sleep 1
      ask_at after
      until_n 20 deep_landed || say "#   run 2k: no deep draft after the asks: $(pill_text)"
    fi
    deep_clear
    esc_check deep_draft_esc_key_stops
    esc_check deep_draft_esc_after_a_dictation_leaves_the_run
    esc_check deep_draft_esc_after_another_card_leaves_the_run
    esc_check deep_ask_esc_key_answers_only_the_ask
    esc_check deep_ask_during_a_dictation_leaves_its_esc
    esc_check deep_start_enter_after_a_project
    # Spec 507-check-it, on the same Claude Code.
    esc_check deep_folder_panel
    esc_check dictation_during_a_check
  fi
  stop
else
  stop
  echo "the rig build's driver did not answer in 60 s" > "$ask_keys/why.txt"
fi
data_dir=""
report_check ask_card_keys ask_keys_verdict "$ask_keys"
report_check deep_draft_esc_key_stops real_esc_verdict "$ask_keys/deep_draft_esc_key_stops"
report_check deep_draft_esc_after_a_dictation_leaves_the_run real_esc_verdict "$ask_keys/deep_draft_esc_after_a_dictation_leaves_the_run"
report_check deep_draft_esc_after_another_card_leaves_the_run real_esc_verdict "$ask_keys/deep_draft_esc_after_another_card_leaves_the_run"
report_check deep_ask_esc_key_answers_only_the_ask real_esc_verdict "$ask_keys/deep_ask_esc_key_answers_only_the_ask"
report_check deep_ask_during_a_dictation_leaves_its_esc real_esc_verdict "$ask_keys/deep_ask_during_a_dictation_leaves_its_esc"
report_check deep_start_enter_after_a_project deep_live_verdict "$ask_keys/deep_start_enter_after_a_project"
report_check deep_folder_panel deep_live_verdict "$ask_keys/deep_folder_panel"
report_check dictation_during_a_check deep_dictation_verdict "$ask_keys/dictation_during_a_check"

# --- Run 2g: how soon the panel shows (spec 1049 AC-13, R-18) -------------------------------------

# The same start for the web panel (native_panel=0) and the native one, OPEN_MS_STARTS times each,
# by turns (open_sides), each with one task: a first open and OPEN_MS_OPENS more, real clicks on
# Hyper, each open closed with a real Escape. The times from the perf marks go to
# open-ms-<side>-<start>.tsv.
for ((start = 1; start <= OPEN_MS_STARTS; start++)); do
  for side in $(open_sides "$start"); do
    name="open-ms-$side-$start"
    data_dir="$work/$name/data"
    marks="$work/$name.marks"
    native_panel=1
    mark="drawn panel"
    if [ "$side" = web ]; then native_panel=0 mark="drawn sheet"; fi
    if HYPERME_PERF_LOG="$marks" HYPERME_NO_WALKTHROUGH=1 start_app "$name" "data_dir = \"$data_dir\"
logs_dir = \"$work/$name/logs\"
[speech]
transcript = \"unused\"
[cleanup]
text = \"Unused.\"
[[tasks]]
title = \"Water the plants\"" && until_n 30 bubble_up; then
      sleep "$SETTLED_S" # #1221
      until_n 10 bubble_up || say "#   run 2g: no bubble window of the app on screen 10 s after the wait"
      hyper_at=$(bubble_centre "$work/windows.tsv" "$pid")
      front
      for ((n = 0; n <= OPEN_MS_OPENS; n++)); do
        click_hyper "run 2g"
        # One open missed makes the check red, so the rest of this start would only use the job's time.
        until_n 10 sheet_open || { say "#   run 2g: $side, start $start, open $((n + 1)): no panel 10 s after the click; no more opens"; break; }
        sleep 0.5
        "$gesture" key escape hid
        until_n 10 sheet_closed || say "#   run 2g: $side, start $start, open $((n + 1)): the panel still open 10 s after Escape"
        sleep 0.5
      done
    else
      say "#   run 2g: $side, start $start: the rig build's driver did not answer, or Hyper did not show"
    fi
    stop
    open_times "$marks" "$mark" > "$work/$name.tsv"
  done
done
native_panel=1
data_dir=""
report_check panel_open_ms panel_open_verdict "$work"

# --- Run 2h: the grip, Reset position and the idle close (spec 1049 slice 6, 5.2, 5.3, R-8) ------

# Two starts of their own, each in a fresh data folder, with the fixture in front; Hyper is clicked
# where it rests (click_hyper, #1221). Each step keeps its evidence in panel6/:
#   grip/   a real click on Hyper opens the panel; the real pointer rests on the grip (the corner
#           farthest from Hyper, grip_point) and the cursor shown there is recorded (cursor.txt,
#           cursor.png: whether the resize cursor shows while another app is in front, 5.3); a
#           real drag of the grip GRIP_DRAG_PT toward Hyper on each axis; real clicks on Hyper close
#           and open it again; a real double-click on the grip; the reader's tree after each step;
#           a real letter typed after the drag and after the double-click, and the fixture's state
#           then (R-42: the grip never takes the keyboard);
#           then Hyper dragged to the right with the panel open, which slides at the margin, and the
#           same drag of the grip there (slid*); then Hyper dragged back
#   reset/  Hyper dragged near the top of the screen with the panel open, so the panel lies below
#           it (its side, as Rust last heard it, in before.txt); Reset position (Settings' own command, bubble_reset_position) glides Hyper to the
#           bottom centre, where below has no room; the frames sampled from just before it for 3 s,
#           with the sampler's clock, and Rust's notes from just before it
#   fade/   #1243: a real click on Hyper closes the open panel; the frames sampled from 1 s before
#           it, with the sampler's clock, and Rust's notes from then
#   hop/    #1239: the panel made as tall as its side allows by a real drag of the grip, then Hyper
#           dragged up with it and dropped where above it is too small to use; then, from the
#           screen's right, the same with a panel made very wide and Hyper dragged left
#   idle/   in the second start, whose quiet time before the panel closes is PANEL6_IDLE_S
#           (HYPERME_RIG_SHEET_IDLE_MS, rig builds only): the real pointer rests on the open panel
#           for twice that and a look, then leaves it; opened again, a real drag of Hyper for the
#           quiet time and a look; Rust's notes from before that drag to the panel's close
PANEL6_IDLE_S=10
PANEL6_POLL_S=5
panel6="$work/panel6"
panel6_scenario() { # <name>: a start with no press, no account and no task
  echo "data_dir = \"$panel6/$1/data\"
logs_dir = \"$panel6/$1/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\""
}
# close_if_open <run>: a real click on Hyper when the panel still shows.
close_if_open() {
  if panel_read; then
    click_hyper "$1"
    until_n 5 panel_gone || say "#   $1: the panel still on screen 5 s after a click on Hyper"
  fi
}
# hop_step <name> <grip's x> <grip's y> <Hyper's x> <Hyper's y>: a real click on Hyper opens the
# panel; a real drag of the grip to that point (empty: where it is on that axis) makes it long; a
# real drag of Hyper there carries it, 2 s, well over the 400 ms hold; a double-click on the grip
# gives the size back and a click on Hyper closes it.
hop_step() {
  local d="$panel6/hop" grip rest=""
  click_hyper "run 2h" && until_n 10 panel_read || return 0
  cp "$work/panel/tree.jsonl" "$d/$1-opened.jsonl"
  if grip=$(grip_point "$work/panel/tree.jsonl" "$hyper_at"); then
    # shellcheck disable=SC2086 # the grip's "x y"
    "$gesture" drag $grip "${2:-${grip% *}}" "${3:-${grip#* }}" 1 > "$d/$1-grip.txt" 2>&1 || true
    sleep 0.5
    panel_read && cp "$work/panel/tree.jsonl" "$d/$1-made.jsonl"
    # shellcheck disable=SC2086 # Hyper's "x y"
    "$gesture" drag $hyper_at "$4" "$5" 2 > "$d/$1-drag.txt" 2>&1 || true
    if until_n 10 hyper_rests; then hyper_at=$rest; echo "$rest" > "$d/$1-hyper.txt"; fi
    rw frames "$pid" 1 "$d/$1-frames.tsv" > "$d/$1-sampler.txt" 2>&1 || true
    if panel_read && cp "$work/panel/tree.jsonl" "$d/$1-dropped.jsonl" && grip=$(grip_point "$d/$1-dropped.jsonl" "$hyper_at"); then
      # shellcheck disable=SC2086 # the grip's "x y"
      "$gesture" doubleclick $grip
      sleep 0.6
    fi
  fi
  close_if_open "run 2h"
}
mkdir -p "$panel6"/{grip,reset,fade,hop,idle} "$work/panel"
data_dir="$panel6/sized/data"
if [ -n "${RIG_READER:-}" ] && HYPERME_NO_WALKTHROUGH=1 start_app panel6-sized "$(panel6_scenario sized)"; then
  if until_n 30 bubble_up; then
    sleep "$SETTLED_S" # #1221
    until_n 10 bubble_up || say "#   run 2h: no bubble window of the app on screen 10 s after the wait"
    hyper_at=$(bubble_centre "$work/windows.tsv" "$pid")
    front
    d="$panel6/grip"
    fixture_state "$d" before
    if click_hyper "run 2h" && until_n 10 panel_read; then
      cp "$work/panel/tree.jsonl" "$d/opened.jsonl"
      echo "$hyper_at" > "$d/hyper.txt"
      if grip=$(grip_point "$d/opened.jsonl" "$hyper_at"); then
        # shellcheck disable=SC2086 # the grip's "x y"
        "$gesture" move $grip
        sleep 0.7
        "$gesture" cursor "$d/cursor.png" > "$d/cursor.txt" 2>&1 || true
        say "#   run 2h: over the grip, with the fixture in front, the cursor is: $(head -1 "$d/cursor.txt")"
        # shellcheck disable=SC2046,SC2086 # two points, "x y" each
        "$gesture" drag $grip $(toward "$grip" "$hyper_at" "$GRIP_DRAG_PT") 1 > "$d/drag.txt" 2>&1 || true
        sleep 0.5
        panel_read && cp "$work/panel/tree.jsonl" "$d/resized.jsonl"
        "$gesture" key a hid
        sleep 1
        fixture_state "$d" dragged
        close_if_open "run 2h"
        if click_hyper "run 2h" && until_n 10 panel_read; then
          cp "$work/panel/tree.jsonl" "$d/reopened.jsonl"
          if grip=$(grip_point "$d/reopened.jsonl" "$hyper_at"); then
            # shellcheck disable=SC2086 # the grip's "x y"
            "$gesture" doubleclick $grip
            sleep 0.6
            panel_read && cp "$work/panel/tree.jsonl" "$d/reset.jsonl"
            "$gesture" key a hid
            sleep 1
            fixture_state "$d" doubled
            home_at=$hyper_at
            # shellcheck disable=SC2086 # Hyper's "x y"
            "$gesture" drag $hyper_at 860 "${hyper_at#* }" 1 > "$d/slid-drag.txt" 2>&1 || true
            if until_n 10 hyper_rests; then hyper_at=$rest; fi
            echo "$hyper_at" > "$d/slid-hyper.txt"
            if panel_read && cp "$work/panel/tree.jsonl" "$d/slid.jsonl" && grip=$(grip_point "$d/slid.jsonl" "$hyper_at"); then
              # shellcheck disable=SC2046,SC2086 # two points, "x y" each
              "$gesture" drag $grip $(toward "$grip" "$hyper_at" "$GRIP_DRAG_PT") 1 > "$d/slid-grip.txt" 2>&1 || true
              sleep 0.5
              panel_read && cp "$work/panel/tree.jsonl" "$d/slid-resized.jsonl"
              # Back to the default size, for the steps after.
              grip=$(grip_point "$d/slid-resized.jsonl" "$hyper_at")
              # shellcheck disable=SC2086 # the grip's "x y"
              "$gesture" doubleclick $grip
              sleep 0.6
            fi
            # shellcheck disable=SC2086 # two points, "x y" each
            "$gesture" drag $hyper_at $home_at 1 > "$d/slid-back.txt" 2>&1 || true
            if until_n 10 hyper_rests; then hyper_at=$rest; fi
          fi
        fi
      fi
      close_if_open "run 2h"
    fi
    d="$panel6/reset"
    # Again when the Mac drew no frame as the glide ended (#1604); a red one stays red.
    for round in 1 2 3; do
      if click_hyper "run 2h" && until_n 10 panel_read; then
        # shellcheck disable=SC2046,SC2086 # Hyper's "x y", then the point 95 pt below the top, where
        # the runner's 768 pt screen has room below for the whole panel
        "$gesture" drag $hyper_at $(awk -v a="$hyper_at" 'BEGIN { split(a, p, " "); printf "%d 95\n", p[1] }') 2 > "$d/drag.txt" 2>&1 || true
        sleep 1
        if until_n 10 hyper_rests; then hyper_at=$rest; fi
        rig_get /rig/panel-log | jq -r '[.[] | select(.what == "placed")] | last | .side' > "$d/before.txt" 2> /dev/null || true
        from=$(panel_log_count)
        rw frames "$pid" 3 "$d/frames.tsv" > "$d/sampler.txt" 2>&1 &
        sampler=$!
        sleep 0.3
        invoke reset bubble_reset_position '{}'
        wait "$sampler" || true
        answer reset > "$d/answer.json"
        panel_log_since "$from" > "$d/log.json"
        panel_read && cp "$work/panel/tree.jsonl" "$d/after.jsonl"
        close_if_open "run 2h"
      fi
      got=0
      why=$(reset_verdict "$d") || got=$?
      reset_again "$got" "$why" || break
      say "#   run 2h: Reset position, round $round: $why"
    done
    d="$panel6/fade"
    if click_hyper "run 2h" && until_n 10 panel_read; then
      sleep 1
      from=$(panel_log_count)
      rw frames "$pid" 5 "$d/frames.tsv" > "$d/sampler.txt" 2>&1 &
      sampler=$!
      sleep 1
      # shellcheck disable=SC2086 # Hyper's "x y"
      "$gesture" click $hyper_at
      wait "$sampler" || true
      panel_log_since "$from" > "$d/log.json"
      close_if_open "run 2h"
    fi
    if until_n 10 hyper_rests; then
      hyper_at=$rest
      home_at=$rest
      # Made 549 pt high; at 150 below Hyper has 490, and above it 51 (the runner's 677 pt area).
      hop_step tall "" 45 "${home_at% *}" 150
      # shellcheck disable=SC2086 # two points, "x y" each
      "$gesture" drag $hyper_at 930 "${home_at#* }" 2 > "$panel6/hop/wide-start.txt" 2>&1 || true
      if until_n 10 hyper_rests; then hyper_at=$rest; fi
      # Made about 860 pt wide; at 250 the right of Hyper has 706, and its left 182.
      hop_step wide 14 "" 250 "${home_at#* }"
    fi
  else
    say "#   run 2h: no bubble window of the app on screen in 30 s"
  fi
  stop
elif [ -n "${RIG_READER:-}" ]; then
  stop
  say "#   run 2h: the rig build's driver did not answer in 60 s"
fi
data_dir="$panel6/idle-start/data"
if [ -n "${RIG_READER:-}" ] && HYPERME_RIG_SHEET_IDLE_MS=$((PANEL6_IDLE_S * 1000)) HYPERME_NO_WALKTHROUGH=1 \
  start_app panel6-idle "$(panel6_scenario idle-start)"; then
  if until_n 30 bubble_up; then
    sleep "$SETTLED_S" # #1221
    until_n 10 bubble_up || say "#   run 2h: no bubble window of the app on screen 10 s after the wait"
    hyper_at=$(bubble_centre "$work/windows.tsv" "$pid")
    front
    d="$panel6/idle"
    if click_hyper "run 2h" && until_n 10 panel_read; then
      cp "$work/panel/tree.jsonl" "$d/opened.jsonl"
      # shellcheck disable=SC2046 # the panel's centre, "x y"
      "$gesture" move $(panel_window_frame "$d/opened.jsonl" | awk '{ printf "%d %d\n", $1 + $3 / 2, $2 + $4 / 2 }')
      sleep $((PANEL6_IDLE_S * 2 + PANEL6_POLL_S))
      panel_read && echo yes > "$d/rest-open"
      "$gesture" move 5 5
      until_n $((PANEL6_IDLE_S + PANEL6_POLL_S + 6)) panel_gone && echo yes > "$d/left-gone"
      close_if_open "run 2h"
      if click_hyper "run 2h" && until_n 10 panel_read; then
        from=$(panel_log_count)
        # shellcheck disable=SC2046,SC2086 # Hyper's "x y", then 200 pt to its left
        "$gesture" drag $hyper_at $(awk -v a="$hyper_at" 'BEGIN { split(a, p, " "); printf "%d %d\n", p[1] - 200, p[2] }') \
          $((PANEL6_IDLE_S + PANEL6_POLL_S)) > "$d/drag.txt" 2>&1 || true
        panel_read && echo yes > "$d/drag-open"
        until_n $((PANEL6_IDLE_S + PANEL6_POLL_S + 6)) panel_gone || say "#   run 2h: the panel still on screen a quiet time and a look after the drop"
        panel_log_since "$from" > "$d/log.json"
      fi
      close_if_open "run 2h"
    fi
  else
    say "#   run 2h: no bubble window of the app on screen in 30 s"
  fi
  stop
elif [ -n "${RIG_READER:-}" ]; then
  stop
  say "#   run 2h: the rig build's driver did not answer in 60 s"
fi
data_dir=""
report_check panel_resizes_from_the_grip grip_verdict "$panel6/grip"
report_check panel_hops_when_unusable hop_verdict "$panel6/hop"
report_check panel_fades_out fade_verdict "$panel6/fade"
report_check panel_follows_reset_position reset_verdict "$panel6/reset"
report_check panel_idle_waits_for_the_pointer idle_pointer_verdict "$panel6/idle" $((PANEL6_IDLE_S * 1000))

# --- Run 2i: the black dictation pill (spec 1364) -------------------------------------------------

# Two starts, the second with Reduce motion on, for AC-5. The dictation key is a real one (Fn, HID):
# held, or pressed twice for hands-free. The fixture's text field lies under Hyper and his pill, so a
# press that came through would show in its log and move its caret. Each step keeps what its verdict
# reads in a folder under look/black-pill, which the workflow keeps on both tries, with a picture of
# the pill (pill.png). The app says its look at start and each verdict asserts that one (section 8):
#   held/      AC-2     one held dictation, and Hyper's own window during it and after
#   short/     #1435    Escape 40, 60 and 80 ms after Fn goes down
#   buttons/   AC-3     hands-free twice: a click between the buttons, then ✓ (finish) or ✕ (cancel)
#   second/    AC-5     full/ and reduced/: two quick clicks on ✓ and on ✕, and one a second later
#   beside/    AC-8     Hyper at the right edge, the panel open, the cursor in its box: a dictation
#                       whose pill is clicked (click), then one into the box (box)
#   dragged/   AC-9     the key held while Hyper is being dragged
#   focus/     AC-11    a click on the held pill's outer part, and hands-free
#   space/     AC-15    the fixture in full screen, which it leaves during the dictation
pills="$work/look/black-pill"
look=""
pill_pid=""
pill_said="remind me to water the plants on friday"
holding=""
# speak <ms> [times]: the dictation key held that long, in the background (wait "$holding").
speak() {
  "$gesture" hold fn "$1" hid "${2:-1}" >> "$pills/hold.txt" 2>&1 &
  holding=$!
}
# pill_on <list>, pill_free <list>, pill_off <list>: the list now; the pill is on screen, is 140 pt
# wide, is gone.
# shellcheck disable=SC2329 # called through until_n
pill_on() { rw list > "$1" 2> /dev/null; dictation_window "$1" "$pid" > /dev/null; }
# shellcheck disable=SC2329 # called through until_n
pill_free() { pill_on "$1" && [ "$(frame_of "$1" "$pid" "Dictation pill" | cut -d' ' -f3)" = 140 ]; }
# shellcheck disable=SC2329 # called through until_n
pill_off() { rw list > "$1" 2> /dev/null; pill_gone "$1" "$pid"; }
# hands_free <list>: a hands-free dictation, its pill in that list; ended by Escape without one.
hands_free() {
  speak 80 2
  wait "$holding"
  until_n 3 pill_free "$1" && return
  "$gesture" key escape hid
  return 1
}
# pill_ended <list>: the pill gone, in that list; one that stays is ended by Escape.
pill_ended() {
  until_n 5 pill_off "$1" && return
  "$gesture" key escape hid
  until_n 5 pill_off "$work/windows.tsv" || say "#   run 2i: the pill still on screen after Escape"
}
# shellcheck disable=SC2329 # called through until_n
cuts_traced() { [ "$(sql "SELECT count(*) FROM trace WHERE kind = 'dictation' AND id > ${traced:-0}")" -ge "$1" ] 2> /dev/null; }
# shellcheck disable=SC2329 # called through until_n
done_over() { [ "$(done_count)" -gt "${1:-0}" ] 2> /dev/null; }
# shellcheck disable=SC2329 # called through until_n
field_says() { fx "value $1/value.txt"; sleep 0.3; [ "$(cat "$1/value.txt" 2> /dev/null)" = "$cleaned" ]; }
# presses_since <line of the fixture's log>
presses_since() { tail -n +$(($1 + 1)) "$flog" | grep '^mousedown ' || true; }
# hyper_colours <folder> <held|after>: how many colours Hyper's own window shows now, above and below
# the pill's rows: macOS's picture of a window has its children in it, and the pill is one.
hyper_colours() {
  local n rows
  # shellcheck disable=SC2086 # three numbers
  n=$(bubble_window "$1/$2.tsv" "$pid") && rows=$(rows_beside_pill "$1/held.tsv" "$pid") \
    && screencapture -x -o -l "$n" "$1/hyper-$2.png" 2> /dev/null \
    && rw colours "$1/hyper-$2.png" beside $rows > "$1/hyper-$2.txt" 2> /dev/null
}
# pill_picture <list> <folder>: the screen around Hyper, for the design pass.
pill_picture() {
  local at
  at=$(bubble_centre "$1" "$pid") || return 0
  screencapture -x -R "$((${at%% *} - 90)),$((${at#* } - 70)),180,140" "$2/pill.png" 2> /dev/null || true
}
# field_under_hyper: the fixture in front, its text field under Hyper where he rests.
field_under_hyper() {
  if ! until_n 5 hyper_rests; then say "#   run 2i: Hyper not at rest"; return 1; fi
  hyper_at=$rest
  fx "home"
  sleep 0.3
  front
  fx "under $hyper_at"
  sleep 0.5
}
# second_clicks <full|reduced>: AC-5's two buttons with that motion.
second_clicks() {
  local d step at from
  mkdir -p "$pills/second/$1"/{finish,cancel}
  rw motion > "$pills/second/$1/motion.txt" 2> /dev/null
  for step in finish cancel; do
    d="$pills/second/$1/$step"
    # ✓ first: its words are the text whose caret ✕ must leave alone.
    if [ "$step" = finish ]; then fx "clear"; else fx "select 3 2"; fi
    fixture_state "$d" before
    if hands_free "$d/free.tsv" && at=$(pill_point "$d/free.tsv" "$pid" "$step"); then
      from=$(wc -l < "$flog")
      # shellcheck disable=SC2086 # the button's "x y"
      "$gesture" twice $at "$PILL_GAP_MS" > "$d/gap.txt" || true
      if [ "$step" = finish ]; then until_n 30 field_says "$d" || say "#   run 2i: the words of ✓ not in the fixture's field"; fi
      fixture_state "$d" after
      presses_since "$from" > "$d/presses.txt"
      from=$(wc -l < "$flog")
      # shellcheck disable=SC2086 # the button's "x y"
      "$gesture" click $at
      sleep 0.5
      presses_since "$from" > "$d/later.txt"
    fi
    pill_ended "$work/windows.tsv"
  done
}
mkdir -p "$pills"
display_wide=$(rw screens 2> /dev/null | sed -nE '1s/.*,([0-9]+)x[0-9]+$/\1/p')
data_dir="$work/black-pill/data"
pill_scenario="data_dir = \"$data_dir\"
logs_dir = \"$work/black-pill/logs\"
[speech]
transcript = \"$pill_said\"
delay_ms = 120
[cleanup]
text = \"$cleaned\""
motion_was=$(rw motion 2> /dev/null) || motion_was=full
ask_motion full
# marks.txt: when the app turned the pill back and took its window away (pill_cuts). Swift only adds to
# a file that is there. A build without the marks is not started: its checks are not measured.
: > "$pills/marks.txt"
if ! pill_marks_in "$binary"; then
  say "#   run 2i: not measured: this rig build does not hold the pill's two marks"
elif HYPERME_NO_WALKTHROUGH=1 HYPERME_PERF_LOG="$pills/marks.txt" start_app black-pill "$pill_scenario" && until_n 30 bubble_up; then
  look=$(dictation_look "$work/app-black-pill.out")
  pill_pid=$pid
  sleep "$SETTLED_S" # #1221
  # A card of the start would make the pill 96 pt (R-7).
  clear_pill
  mkdir -p "$pills"/{held,short,buttons/finish,buttons/cancel,beside/box,beside/click,dragged,focus,space} "$work/panel"

  # AC-2.
  d="$pills/held"
  front
  rw list > "$d/before.tsv" 2> /dev/null
  was=$(done_count)
  speak 4000
  if until_n 2 pill_on "$d/held.tsv"; then
    # The fade is over.
    sleep 0.5
    rw list > "$d/held.tsv" 2> /dev/null
    hyper_colours "$d" held
    pill_picture "$d/held.tsv" "$d"
  fi
  wait "$holding"
  until_n 30 done_over "$was" || say "#   run 2i: the held dictation not done in 30 s"
  pill_ended "$d/after.tsv"
  sleep 1
  hyper_colours "$d" after

  # #1435 AC-3: cut short by Escape: a short tap keeps recording for the double press, so it cuts
  # nothing. One program presses Fn and then Escape, so that Escape comes while the pill opens: one
  # started once the pill was seen came after it had opened, six times of six (run 53128107231). The
  # three times say when to press and are no limit: early, for more chances to find the pill opening.
  d="$pills/short"
  cp "$pills/held/held.tsv" "$d/held.tsv" 2> /dev/null
  traced=$(sql "SELECT coalesce(max(id), 0) FROM trace")
  cut=0
  for after in 40 60 80; do
    cut=$((cut + 1))
    rw frames "$pid" 4 "$d/frames-$cut.tsv" "Dictation pill" >> "$d/sampler.txt" 2>&1 &
    sampler=$!
    sleep 1
    "$gesture" cut 900 "$after" >> "$d/cuts.txt" 2>> "$pills/hold.txt" || say "#   run 2i: a cut at $after ms failed"
    wait "$sampler"
    until_n 10 cuts_traced "$cut" || say "#   run 2i: cut $cut not traced in 10 s"
    # Before the next press: a later dictation brings back a Hyper that this one lost.
    pill_ended "$d/after-$cut.tsv"
    sleep 1
    hyper_colours "$d" "after-$cut"
  done
  cat "$d"/frames-[123].tsv > "$d/frames.tsv" 2> /dev/null
  # How each ended: a dictation that failed takes the pill away as soon as Escape does.
  # The newest three: the trace of the held dictation before them may be written after `traced` was read.
  sql "SELECT outcome FROM trace WHERE kind = 'dictation' AND id > ${traced:-0} ORDER BY id DESC LIMIT 3" > "$d/outcomes.txt" 2>&1 || true
  cp "$pills/marks.txt" "$d/marks.txt" 2> /dev/null
  # Said whatever the verdict, green too: nothing else tells how soon the app acts on Escape.
  while IFS= read -r line; do say "#   run 2i: $line"; done <<< "$(pill_cuts "$d")"

  # AC-3.
  if field_under_hyper; then
    for step in finish cancel; do
      d="$pills/buttons/$step"
      fx "clear"
      sleep 0.5
      was=$(done_count)
      from=$(wc -l < "$flog")
      if hands_free "$d/free.tsv"; then
        pill_picture "$d/free.tsv" "$d"
        # shellcheck disable=SC2046 # two numbers
        "$gesture" click $(pill_point "$d/free.tsv" "$pid" middle)
        sleep 1
        rw list > "$d/middle.tsv" 2> /dev/null
        if at=$(pill_point "$d/middle.tsv" "$pid" "$step"); then
          # shellcheck disable=SC2086 # the button's "x y"
          "$gesture" click $at
          echo yes > "$d/clicked"
        fi
        if [ "$step" = finish ]; then until_n 30 field_says "$d" || true; fi
        # Time for a second paste, or for ✕'s words, to land.
        sleep 4
      fi
      pill_ended "$d/after.tsv"
      presses_since "$from" > "$d/presses.txt"
      fx "value $d/value.txt"
      sleep 0.5
      now=$(done_count)
      if is_count "$was" && is_count "$now"; then echo $((now - was)) > "$d/done.txt"; fi
    done

    # AC-5, as macOS is.
    second_clicks full

    # AC-11.
    d="$pills/focus"
    fx "select 3 2"
    fixture_state "$d" before
    was=$(done_count)
    from=$(wc -l < "$flog")
    speak 9000
    if until_n 2 pill_on "$d/held.tsv"; then
      fixture_state "$d" held
      if at=$(pill_point "$d/held.tsv" "$pid" outer); then
        # shellcheck disable=SC2086 # the point's "x y"
        "$gesture" click $at
        echo yes > "$d/clicked"
      fi
      fixture_state "$d" clicked
      rw list > "$d/clicked.tsv" 2> /dev/null
    fi
    wait "$holding"
    until_n 30 done_over "$was" || say "#   run 2i: the clicked dictation not done in 30 s"
    # Its words land and move the caret; from there again, hands-free.
    sleep 2
    fx "select 5 0"
    fixture_state "$d" rest
    if hands_free "$d/free.tsv"; then
      fixture_state "$d" free
      # shellcheck disable=SC2046 # two numbers
      "$gesture" click $(pill_point "$d/free.tsv" "$pid" cancel)
    fi
    pill_ended "$work/windows.tsv"
    presses_since "$from" > "$d/presses.txt"
  fi
  fx "home"
  sleep 0.5

  # AC-9: along the bottom, so the pill's place on Hyper is the same at both ends.
  d="$pills/dragged"
  front
  if until_n 5 hyper_rests; then
    hyper_at=$rest
    was=$(done_count)
    rw frames "$pid" 7 "$d/frames.tsv" "Dictation pill" > "$d/sampler.txt" 2>&1 &
    sampler=$!
    (
      sleep 1.5
      "$gesture" hold fn 2500 hid &
      sleep 1.5
      rw list > "$d/during.tsv" 2> /dev/null
      wait
    ) > "$d/hold.txt" 2>&1 &
    holding=$!
    # shellcheck disable=SC2086 # Hyper's "x y"
    "$gesture" drag $hyper_at $((${hyper_at%% *} - 200)) "${hyper_at#* }" 4 > "$d/drag.txt" 2>&1 || true
    wait "$holding" "$sampler"
    until_n 30 done_over "$was" || say "#   run 2i: the dragged dictation not done in 30 s"
  fi
  pill_ended "$work/windows.tsv"
  invoke reset bubble_reset_position '{}'
  answer reset > /dev/null
  sleep 2

  # AC-15. Entering and leaving full screen each change the Space.
  d="$pills/space"
  front
  # shellcheck disable=SC2329 # called through until_n
  fixture_is() { [ "$(grep -xE 'fullscreen|windowed' "$flog" | tail -1)" = "$1" ]; }
  was=$(done_count)
  fx "fullscreen on"
  if until_n 10 fixture_is fullscreen; then
    sleep 1
    speak 12000
    if until_n 2 pill_on "$d/full.tsv"; then
      sleep 0.5
      rw list > "$d/full.tsv" 2> /dev/null
      pill_picture "$d/full.tsv" "$d"
    fi
    fx "fullscreen off"
    until_n 6 fixture_is windowed || say "#   run 2i: the fixture did not leave full screen in 6 s"
    sleep 0.5
    rw list > "$d/space.tsv" 2> /dev/null
    wait "$holding"
    until_n 30 done_over "$was" || say "#   run 2i: the full-screen dictation not done in 30 s"
  else
    say "#   run 2i: the fixture did not fill the screen in 10 s"
    # One asked for while it still changes can be lost.
    fx "fullscreen off"
    until_n 6 fixture_is windowed || { fx "fullscreen off"; until_n 6 fixture_is windowed || true; }
  fi
  pill_ended "$work/windows.tsv"

  # AC-8.
  d="$pills/beside"
  if [ -n "${RIG_READER:-}" ] && until_n 5 hyper_rests; then
    # shellcheck disable=SC2086 # Hyper's "x y"
    "$gesture" drag $rest 960 330 2 > "$d/drag.txt" 2>&1 || true
    front
    fx "clear"
    click_hyper "run 2i"
    if until_n 10 panel_read && at=$(panel_point "$work/panel/tree.jsonl" ask); then
      # shellcheck disable=SC2086 # the box's "x y"
      "$gesture" click $at
      sleep 1
      printf 'before the pill' | pbcopy
      was=$(done_count)
      speak 6000
      if until_n 2 pill_on "$d/click/held.tsv" && at=$(pill_point "$d/click/held.tsv" "$pid" middle); then
        # shellcheck disable=SC2086 # the pill's "x y"
        "$gesture" click $at
        sleep 1
      fi
      rw list > "$d/click/clicked.tsv" 2> /dev/null
      wait "$holding"
      until_n 30 done_over "$was" || say "#   run 2i: the dictation whose pill was clicked not done in 30 s"
      sleep 2
      pbpaste > "$d/click/clip.txt" 2> /dev/null
      fx "value $d/click/value.txt"
      if panel_gone; then click_hyper "run 2i"; fi
      if until_n 10 panel_read; then box_value "$work/panel/tree.jsonl" > "$d/click/said.txt"; fi
    fi
    # The box is empty again, so the words of the next one are all it holds.
    if at=$(panel_point "$work/panel/tree.jsonl" ask); then
      # shellcheck disable=SC2086 # the box's "x y"
      "$gesture" click $at
      sleep 1
      if panel_read && box_has_cursor "$work/panel/tree.jsonl"; then rw list > "$d/box/before.tsv" 2> /dev/null; fi
      was=$(done_count)
      speak 3000
      if until_n 2 pill_on "$d/box/held.tsv"; then pill_picture "$d/box/held.tsv" "$d/box"; fi
      wait "$holding"
      until_n 30 done_over "$was" || say "#   run 2i: the dictation into the box not done in 30 s"
      sleep 1
      if panel_read; then box_value "$work/panel/tree.jsonl" > "$d/box/said.txt"; fi
      fx "value $d/box/value.txt"
      sleep 0.5
    fi
  fi
else
  say "#   run 2i: the rig build's driver did not answer in 60 s, or no Hyper on screen 30 s later"
fi
stop
# AC-5 again with Reduce motion on, which the app reads as it starts; the exit trap puts it back too.
# Hyper from his own place again: AC-8 left him at the right edge, where the pill slides over him.
rm -f "$data_dir/bubble-place.json"
ask_motion reduced
if HYPERME_NO_WALKTHROUGH=1 start_app black-pill-reduced "$pill_scenario" && until_n 30 bubble_up; then
  sleep "$SETTLED_S" # #1221
  clear_pill
  if field_under_hyper; then second_clicks reduced; fi
  fx "home"
else
  say "#   run 2i: with Reduce motion, the rig build's driver did not answer in 60 s, or no Hyper on screen 30 s later"
fi
stop
# Run 3 measures idle and the soak with a Hyper that moves, as most people have it.
ask_motion full
data_dir=""
report_check black_pill_held black_pill_verdict held "$look" "$pill_pid" "$pills/held"
report_check black_pill_cut_short black_pill_verdict cut_short "$look" "$pill_pid" "$pills/short"
report_check black_pill_buttons black_pill_verdict buttons "$look" "$pill_pid" "$pills/buttons" "$cleaned"
report_check black_pill_second_click black_pill_verdict second_click "$look" "$pill_pid" "$pills/second"
report_check black_pill_beside_panel black_pill_verdict beside_panel "$look" "$pill_pid" "$pills/beside" "$cleaned"
report_check black_pill_dragged black_pill_verdict dragged "$look" "$pill_pid" "$pills/dragged"
report_check black_pill_keeps_focus black_pill_verdict keeps_focus "$look" "$pill_pid" "$pills/focus"
report_check black_pill_full_screen black_pill_verdict full_screen "$look" "$pill_pid" "$pills/space" "$display_wide"

# --- Run 2c: the command key opens the Commands host (spec 1037, R-9) ---------------------------

# Automatic with a scored Commands model on a host of its own (automatic_config, the scored
# stand-in on a port of its own), its key saved, and a command key set. Nothing is selected, so a
# command stage 1 cannot decide is one joined call to that host. A real press of the dictation key
# (Fn) must not warm it (the owner's Q-8, #1087); a real press of the command key (right Option)
# must warm it before the command is sent. The rig's /rig/hits says, in order, which port each
# warm-up (`GET /v1/models`) and each model request reached.
warm_scenario="data_dir = \"$work/run2c/data\"
logs_dir = \"$work/run2c/logs\"
selection = \"\"
[speech]
transcript = \"pasa lo del seguro del coche al lunes\"
delay_ms = 120
[cleanup]
text = \"Pasa lo del seguro del coche al lunes.\"
[[commands]]
when = \"seguro del coche\"
tool = \"add_tasks\"
arguments = '{\"tasks\":[{\"title\":\"seguro del coche\"}]}'"
data_dir="$work/run2c/data"
warm_port=""
after_fn=""
after_command=""
press_waits=""
hits_now() { rig_get /rig/hits; }
hits_count() { hits_now | jq -er 'length' 2> /dev/null; }
# shellcheck disable=SC2329 # called through until_n
# hits_with <count> <port> <hit>: true once an entry after the first <count> is <hit> on <port>
# (on any port when <port> is empty).
hits_with() {
  hits_now | jq -ec --argjson n "$1" --arg p "$2" --arg h "$3" \
    '.[$n:] | select(any(.[]; .hit == $h and ($p == "" or (.port | tostring) == $p)))' > /dev/null 2>&1
}
# shellcheck disable=SC2329 # called through until_n
two_presses_traced() { [ "$(sql "SELECT count(*) FROM span WHERE name = 'dictation'" 2> /dev/null)" -ge 2 ] 2> /dev/null; }
hits_from() { hits_now | jq -c --argjson n "$1" '.[$n:]' 2> /dev/null; }
if HYPERME_NO_WALKTHROUGH=1 start_app run2c "$warm_scenario"; then
  stop
  automatic_config "$data_dir/config.toml" || say "#   run 2c: no cleanup stand-in in its config"
  awk '{ print } $0 == "hotkey = \"fn\"" { print "command_hotkey = \"right_option\"" }' \
    "$data_dir/config.toml" > "$data_dir/config.toml.new" && mv "$data_dir/config.toml.new" "$data_dir/config.toml"
  warm_port=$(scored_port)
  # Its own name, so the first start's log stays (review).
  if HYPERME_NO_WALKTHROUGH=1 start_app run2c-auto "$warm_scenario"; then
    mkdir -p "$work/run2c"
    invoke key key_set "{\"role\":\"commands\",\"key\":\"rig-test-key\",\"provider\":\"$scored\"}"
    answer key > "$work/run2c/key.json"
    sleep "$SETTLED_S" # #1221
    front
    # The dictation key: a dictation, whose cleanup request says the press landed. A count not
    # read leaves the window empty, so the verdict is red, never widened (review).
    before=$(hits_count)
    "$gesture" hold fn 1600 hid > "$work/run2c/fn.txt" 2>&1 || true
    if is_count "$before"; then
      until_n 30 hits_with "$before" "" rig || say "#   run 2c: no cleanup request in 30 s after the dictation key"
      sleep 3
      after_fn=$(hits_from "$before")
    fi
    # The command key: a command, whose joined call reaches the Commands host.
    before=$(hits_count)
    "$gesture" hold right_option 1600 hid > "$work/run2c/command.txt" 2>&1 || true
    # A count not read leaves the window empty, so the verdict is red, never widened (review).
    if is_count "$before"; then
      until_n 30 hits_with "$before" "$warm_port" "$scored_model" || say "#   run 2c: no request to the Commands host in 30 s after the command key"
      after_command=$(hits_from "$before")
    fi
    # Evidence: every hit of the run, and how the dictation and the command ended.
    hits_now > "$work/run2c/hits.json" 2>&1 || true
    sql "SELECT outcome, count(*) FROM trace GROUP BY outcome" > "$work/run2c/outcomes.txt" 2>&1 || true
    # #1224 AC-10: each press's wait in microseconds, `none` for a trace without one. A trace is
    # stored when its dictation ends.
    until_n 30 two_presses_traced || say "#   run 2c: fewer than two dictations traced 30 s after the presses"
    press_waits=$(sql "SELECT group_concat(coalesce(json_extract(fields, '\$.press_wait_us'), 'none'), ' ') FROM span WHERE name = 'dictation'" 2> /dev/null) || press_waits=""
  else
    say "#   run 2c: the rig build's driver did not answer in 60 s after the restart"
  fi
  stop
else
  stop
  say "#   run 2c: the rig build's driver did not answer in 60 s"
fi
report_check command_key_warms_the_commands_host warm_verdict "${warm_port:-0}" "$scored_model" "$after_fn" "$after_command"
report_check a_real_key_press_is_timed press_wait_verdict "$press_waits"
data_dir=""

# --- Run 2l: the agent's card (spec 922, AC-22) -------------------------------------------------

# The end-to-end run's calendar, words and model (agent_script, agent_config), "Let Hyper work
# things out" on in the config. The calendar is held while the step is looked at (hold_back,
# let_go). Then the same question again, and a real Escape while the calendar is held (AC-18). The
# fixture's log is judged from this run's start on: an earlier run's fault is not this one's.
agent_live="$work/run2l"
data_dir="$agent_live/data"
mkdir -p "$agent_live"
# AGENT_BOAT_ASK with no calendar named: this run has one account.
boat_ask="Hyper, see when I am free for a boat visit and have it in my calendar"
agent_scenario="data_dir = \"$data_dir\"
logs_dir = \"$agent_live/logs\"
selection = \"\"
[speech]
transcripts = [\"$AGENT_ASK\", \"$AGENT_ASK\", \"$AGENT_ASK\", \"$AGENT_ASK\", \"$AGENT_ASK\", \"$AGENT_ASK\", \"$AGENT_CAR_ASK\", \"$AGENT_CAR_ASK\", \"$AGENT_CAR_ASK\"]
transcript = \"$boat_ask\"
delay_ms = 120
[cleanup]
text = \"$answer\"
$(agent_script)
[google]
seed = \"$root/rig/google/agent.toml\"
[[google.accounts]]
label = \"$AGENT_LABEL\"
features = [\"calendar\"]"
# The event of the last presses, on the day agent_script gives it, as Google is to be told of it.
boat_day=$(seed_day $((AGENT_CAR_AT + 86400)) "$(date +%s)" %F)
boat_event=$(event_of "$AGENT_BOAT" "${boat_day}T12:00:00" "${boat_day}T12:30:00" "$AGENT_LABEL")
agent_answered=""
agent_typed=""
agent_entered=""
agent_quiet=""
agent_home=""
agent_back=""
agent_early=""
agent_click=""
agent_late=""
agent_told=""
# A real click on the agent's card's "Paste as text".
click_words() {
  local point
  if point=$(page_point "[...document.querySelectorAll('#card .more-row button')].find((b) => b.innerText === 'Paste as text')"); then
    # shellcheck disable=SC2086 # the point's "x y"
    "$gesture" click $point
  else
    missed_click "run 2l: no point for Paste as text"
  fi
}
card_title() { js pill "return document.querySelector('#card h1').textContent" | jq -r '. // empty'; }
AGENT_CAR_STEP="Looking at your calendar: car check-up"
# The card says its keys once it holds them.
# shellcheck disable=SC2329 # called through until_n
keys_shown() { [ "$(js pill "return !!document.querySelector('#card kbd')")" = true ]; }
returns_since() { tail -n +$(($1 + 1)) "$flog" | grep -c '^keydown code=36$' || true; }
# car_return <left|return|none>: the to-do asked for by voice, with that key really pressed while the
# agent's card says what it looks at, or none. The to-do's card up for longer than its first half second, a real
# Return: what the card said of its keys, the Returns the fixture got before the card and after it, and the
# to-dos that came.
car_return() {
  local agent before from early=0 keys=none
  clear_pill
  front > /dev/null
  before=$(car_todos)
  agent=$(asked_of rig-agent)
  hold_back answers || say "#   run 2l: the model could not be held" >&2
  rig_post /rig/press > "$agent_live/press-$1.json"
  until_n 40 car_held "$agent" || say "#   run 2l: the agent did not look for the event" >&2
  until_n 10 page_has pill "$AGENT_CAR_STEP" || say "#   run 2l: no step on the card for the to-do: $(pill_text)" >&2
  # With no keys to begin with, the card says nothing of which it has: no result, which is red.
  if ! until_n 3 keys_shown; then
    say "#   run 2l: the agent's card does not say its keys" >&2
    let_go
    clear_pill
    return
  fi
  # The agent's card is up for longer than a card's first half second, so it has all the keys it takes. Then
  # longer than a card's own wait after a key (card_keys::TYPING_GRACE), so only the count can tell.
  sleep 1
  from=$(wc -l < "$flog")
  if [ "$1" != none ]; then "$gesture" key "$1" hid; sleep 2; fi
  early=$(returns_since "$from")
  let_go
  if until_n 20 car_card; then
    sleep 2
    if page_has pill "Click to confirm"; then
      keys=click
    elif [ "$(js pill "return !!document.querySelector('#card kbd')")" = true ]; then
      keys=held
    fi
    from=$(wc -l < "$flog")
    "$gesture" key return hid
    sleep 2
    echo "$keys $early $(returns_since "$from") $(($(car_todos) - before))"
  else
    say "#   run 2l: no card for the to-do: $(pill_text)" >&2
  fi
  clear_pill
}
# told_since <n>: the events Google was told of since then, and those of them that are the card's.
told_since() { echo "$(event_writes "$1" | grep -c . || true) $(event_writes "$1" | grep -cxF "$boat_event" || true)"; }
card_height() { js pill "const c = document.getElementById('card'); return c && !c.hidden ? Math.round(c.getBoundingClientRect().height) : 0"; }
agent_up=0
esc_turn=""
esc_before=""
esc_after=""
words_said=""
words_turn=""
words_before=""
words_after=""
words_clip=""
placed_words=""
placed_card=""
placed_clip=""
if HYPERME_NO_WALKTHROUGH=1 start_app run2l "$agent_scenario"; then
  stop
  if agent_config "$data_dir/config.toml" \
    && awk '{ print } $0 == "[commands]" { print "work_it_out = true" }' "$data_dir/config.toml" > "$data_dir/config.toml.new" \
    && mv "$data_dir/config.toml.new" "$data_dir/config.toml"; then
    agent_up=1
  else
    say "#   run 2l: its config could not be given a model for the agent"
  fi
else
  stop
  say "#   run 2l: the rig build's driver did not answer in 60 s"
fi
# AC-24, R-33: a start of its own, where the only key is one typed in Home: no key of another app was heard, so
# the card of the to-do takes a click. After one typed in the fixture, the next card has its keys.
if [ "$agent_up" = 1 ]; then
  # Home over the fixture's field, as home_up looks for it.
  printf '{"x":60,"y":40,"width":900,"height":680}' > "$data_dir/home-window.json"
  if HYPERME_NO_WALKTHROUGH=1 start_app run2l-home "$(printf '%s\n' "$agent_scenario" | sed "s|^transcripts = .*|transcripts = [\"$AGENT_CAR_ASK\", \"$AGENT_CAR_ASK\"]|")"; then
    sleep "$SETTLED_S" # #1221
    if until_n 10 page_has pill "Good morning"; then clear_pill; fi
    if open_home history && until_n 10 home_up && "$gesture" key left hid && sleep 1 && gone_home; then
      # car_return clicks the fixture to the front first.
      agent_home=$(car_return none)
      "$gesture" key left hid
      sleep 1
      agent_back=$(car_return none)
    else
      say "#   run 2l: no key was typed in Home"
    fi
  else
    say "#   run 2l: the rig build's driver did not answer in 60 s for the key in Home"
  fi
  stop
fi
front
held=$(sel_of "$last_front")
expect_before=$expect
expect="$agent_live/expect.txt"
: > "$expect"
agent_from=$(wc -l < "$flog")
fx "mark watch"
if [ "$agent_up" = 1 ] && HYPERME_NO_WALKTHROUGH=1 start_app run2l-agent "$agent_scenario"; then
  # The morning card first, so the agent's rises by itself.
  if until_n 10 page_has pill "Good morning"; then clear_pill; fi
  hold_back searches || say "#   run 2l: the calendar could not be held"
  rig_post /rig/press > "$agent_live/press.json"
  step_height=0
  if until_n 40 page_has pill "$AGENT_STEP"; then
    moment agent_card_rose "$held"
    step_height=$(card_height)
  else
    echo "agent_card_rose $held" >> "$expect"
    say "#   run 2l: no step on the card in 40 s: $(pill_text)"
  fi
  let_go
  if until_n 30 page_has pill "What Hyper used"; then
    sleep 1
    moment agent_card_grew "$held"
    answer_height=$(card_height)
    if ! is_count "$step_height" || ! is_count "$answer_height" || [ "$answer_height" -le "$step_height" ]; then
      echo "agent_card_taller $held" >> "$expect"
      say "#   run 2l: the card did not grow: $step_height points at the step, $answer_height at the answer"
    fi
    "$gesture" key escape hid
    if until_n 10 card_gone; then
      moment agent_card_left "$held"
    else
      echo "agent_card_left $held" >> "$expect"
      say "#   run 2l: the card still shown 10 s after Escape"
    fi
  else
    printf 'agent_card_grew %s\nagent_card_left %s\n' "$held" "$held" >> "$expect"
    say "#   run 2l: no answer on the card in 30 s: $(pill_text)"
  fi
  # AC-18: the real Escape while the calendar is read, then what a request still going would do.
  clear_pill
  hold_back searches || say "#   run 2l: the calendar could not be held again"
  rig_post /rig/press > "$agent_live/press2.json"
  if until_n 40 page_has pill "$AGENT_STEP"; then
    until_n 3 keys_shown || say "#   run 2l: the step's card does not say its keys"
    esc_before=$(asked_of rig-agent)
    "$gesture" key escape hid
    until_n 5 turn_is "Lucía Prado" 1 "failed:Cancelled" || say "#   run 2l: the turn 5 s after Escape: $(turn_of "Lucía Prado")"
    let_go
    # shellcheck disable=SC2329 # called through until_n
    asked_more() { [ "$(asked_of rig-agent)" != "$esc_before" ]; }
    until_n 3 asked_more || true
    esc_after=$(asked_of rig-agent)
    esc_turn=$(turn_of "Lucía Prado")
  else
    let_go
    say "#   run 2l: no step on the card the second time in 40 s: $(pill_text)"
  fi
  # AC-18a: a real click on "Paste as text" while the calendar is read: the words go into the fixture's
  # empty field, and nothing more is asked.
  clear_pill
  sleep "$SETTLED_S" # #1221
  front
  fx "clear"
  sleep 0.5
  printf 'rig-live words' | pbcopy
  hold_back searches || say "#   run 2l: the calendar could not be held for Paste as text"
  rig_post /rig/press > "$agent_live/press3.json"
  if until_n 40 page_has pill "$AGENT_STEP"; then
    words_said=$(card_title)
    words_before=$(asked_of rig-agent)
    click_words
    until_n 5 turn_is "Lucía Prado" 1 "failed:Cancelled" || say "#   run 2l: the turn 5 s after Paste as text: $(turn_of "Lucía Prado")"
    let_go
    # shellcheck disable=SC2329 # called through until_n
    words_asked_more() { [ "$(asked_of rig-agent)" != "$words_before" ]; }
    until_n 3 words_asked_more || true
    words_after=$(asked_of rig-agent)
    words_turn=$(turn_of "Lucía Prado")
    fx "value $agent_live/words.txt"
    sleep 1
    words_clip=$(pbpaste 2> /dev/null)
  else
    let_go
    say "#   run 2l: no step on the card for Paste as text in 40 s: $(pill_text)"
  fi
  # AC-18a: on a whole answer the words are pasted, not the answer.
  clear_pill
  front
  fx "clear"
  rig_post /rig/press > "$agent_live/press4.json"
  if until_n 40 page_has pill "What Hyper used"; then
    sleep 1
    placed_words=$(card_title)
    click_words
    sleep 3
    fx "value $agent_live/placed.txt"
    sleep 1
  else
    say "#   run 2l: no whole answer for Paste as text in 40 s: $(pill_text)"
  fi
  # And with the password field focused by then they are only copied, and the card says so.
  clear_pill
  hold_back searches || say "#   run 2l: the calendar could not be held for the password field"
  rig_post /rig/press > "$agent_live/press5.json"
  if until_n 40 page_has pill "$AGENT_STEP"; then
    fx "focus secure"
    sleep 0.5
    click_words
    until_n 5 page_has pill "Copied, not pasted" || true
    placed_card=$(pill_text)
    placed_clip=$(pbpaste 2> /dev/null)
    fx "state placed"
    sleep 0.5
  else
    say "#   run 2l: no step on the card for the password field in 40 s: $(pill_text)"
  fi
  let_go
  fx "focus text"
  # R-33: a real key while the agent works, and the answer then drawn on the same card: a later Return is the
  # app's.
  clear_pill
  front > /dev/null
  hold_back searches || say "#   run 2l: the calendar could not be held for the key before the answer"
  rig_post /rig/press > "$agent_live/press6.json"
  if until_n 40 page_has pill "$AGENT_STEP" && until_n 3 keys_shown; then
    sleep 1
    "$gesture" key left hid
    sleep 2
    let_go
    if until_n 30 page_has pill "What Hyper used"; then
      sleep 2
      answered_keys=none
      if page_has pill "Click to confirm"; then answered_keys=click; elif keys_shown; then answered_keys=held; fi
      answered_from=$(wc -l < "$flog")
      "$gesture" key return hid
      sleep 2
      agent_answered="$answered_keys $(returns_since "$answered_from")"
    else
      say "#   run 2l: no answer after the key in 30 s: $(pill_text)"
    fi
  else
    let_go
    say "#   run 2l: no step with its keys on the card before the key: $(pill_text)"
  fi
  # AC-24: a Return meant for the app in front, and one for the card.
  agent_typed=$(car_return left)
  agent_entered=$(car_return return)
  agent_quiet=$(car_return none)
  # AC-24: a real Return in the first half second of an event's card, a real click on that same card, and a
  # Return later than that on another. One sent too late is asked again, as in early-enter.
  for _ in 1 2 3 4 5 6; do
    front > /dev/null
    sleep 1
    agent_mark=$(record_count)
    agent_early=$(event_return 0 "" "$AGENT_BOAT")
    if [ -n "$agent_early" ] && [ "${agent_early%% *}" -le "$EARLY_ENTER_MS" ]; then break; fi
    say "#   run 2l: the early Return was not in time: '$agent_early'"
  done
  agent_told=$(told_since "$agent_mark")
  if point=$(page_point "document.querySelector('#card button.main')"); then
    # shellcheck disable=SC2086 # the point's "x y"
    "$gesture" click $point
    until_n 15 page_has pill "Added to your calendar" || say "#   run 2l: no done card after the click: $(pill_text)"
    sleep 1
    agent_told="$agent_told $(told_since "$agent_mark")"
    agent_click=$(($(event_writes "$agent_mark" | grep -c . || true)))
  else
    missed_click "run 2l: no point for the event's button"
  fi
  front > /dev/null
  sleep 1
  agent_mark=$(record_count)
  agent_late=$(event_return 1 "" "$AGENT_BOAT")
  agent_told="$agent_told $(told_since "$agent_mark")"
  clear_pill
else
  printf 'agent_card_rose -\nagent_card_grew -\nagent_card_left -\n' >> "$expect"
  if [ "$agent_up" = 1 ]; then say "#   run 2l: the rig build's driver did not answer in 60 s after the restart"; fi
fi
fx "mark unwatch"
stop
sleep 0.5
tail -n +$((agent_from + 1)) "$flog" > "$agent_live/fixture.log"
report_check agent_card_keeps_focus focus_verdict "$agent_live/fixture.log" "$agent_live/expect.txt" "$fixture_pid_logged"
report_check agent_esc_cancels agent_esc_verdict "$esc_turn" "$esc_before" "$esc_after"
report_check agent_words_pasted agent_words_verdict "$agent_live/words.txt" "$words_said" "$words_turn" "$words_before" "$words_after" "rig-live words" "$words_clip"
report_check agent_words_placed agent_words_placed_verdict "$agent_live/placed.txt" "$placed_words" "$placed_card" "$(secure_of placed)" "$placed_clip"
report_check agent_answer_after_typing agent_answered_verdict "$agent_answered"
report_check agent_card_after_typing agent_typing_verdict "$agent_typed" "$agent_entered" "$agent_quiet" "$agent_home" "$agent_back"
report_check agent_event_takes_return agent_event_verdict "$agent_early" "$agent_click" "$agent_late" "$agent_told"
fx "clear"
expect=$expect_before

# --- Run 2l: pictures of the answer card beside Hyper ---------------------------------------------

# To be looked at, and read by no check: look/agent-card/rest.png with the card and Hyper at rest, and
# dictating.png while the dictation key is held. Only when asked for by name (agent_card_picture). A start of its own after the run's checks, so that
# its two presses have their words: the question, then a dictation.
pair="$work/look/agent-card"
pair_scenario=$(printf '%s\n' "$agent_scenario" \
  | sed "s/^transcripts = .*/transcripts = [\"$AGENT_ASK\", \"the boat left the harbour a little after nine this morning\"]/")
# pair_picture <name>: the screen with Hyper, the card and the recording pill when there is one, and
# 12 points around them, kept on the first screen.
pair_picture() {
  local list="$pair/$1.tsv" hyper card pill area
  rw list > "$list" 2> /dev/null
  hyper=$(bubble_window "$list" "$pid") || { say "#   run 2l: no picture '$1': Hyper's window not found"; return; }
  card=$(panel_window "$list" "$pid") || { say "#   run 2l: no picture '$1': the card's window not found"; return; }
  pill=$(dictation_window "$list" "$pid") || pill=""
  area=$(awk -F'\t' -v ids=" $hyper $card $pill " -v screen="$(rw screens 2> /dev/null | head -1)" '
    index(ids, " " $1 " ") {
      if (!n++ || $6 < left) left = $6
      if (n == 1 || $7 < top) top = $7
      if (n == 1 || $6 + $8 > right) right = $6 + $8
      if (n == 1 || $7 + $9 > bottom) bottom = $7 + $9
    }
    END {
      left -= 12; top -= 12; right += 12; bottom += 12
      if (split(screen, s, /[,x]/) == 4) {
        if (left < s[1]) left = s[1]
        if (top < s[2]) top = s[2]
        if (right > s[1] + s[3]) right = s[1] + s[3]
        if (bottom > s[2] + s[4]) bottom = s[2] + s[4]
      }
      printf "%d,%d,%d,%d\n", left, top, right - left, bottom - top
    }' "$list")
  screencapture -x -R "$area" "$pair/$1.png" 2> /dev/null || say "#   run 2l: no picture '$1': the capture of $area failed"
}
# shellcheck disable=SC2329 # called through until_n
pair_pill_up() { rw list > "$pair/pill.tsv" 2> /dev/null; dictation_window "$pair/pill.tsv" "$pid" > /dev/null; }
pair_done() { sql "SELECT count(*) FROM dictations WHERE state = 'done'"; }
# shellcheck disable=SC2329 # called through until_n
pair_done_over() { [ "$(pair_done)" -gt "${1:-0}" ] 2> /dev/null; }
pair_pictures() {
  # A click not made here is no check's fault.
  local missed_clicks="" was key
  front
  rig_post /rig/press > "$pair/press.json"
  if ! until_n 30 page_has pill "What Hyper used"; then
    say "#   run 2l: no pictures: no answer on the card in 30 s: $(pill_text)"
    return
  fi
  sleep 1
  pair_picture rest
  was=$(pair_done)
  "$gesture" hold fn 6000 hid 1 > "$pair/hold.txt" 2>&1 &
  key=$!
  until_n 3 pair_pill_up || say "#   run 2l: no recording pill's window 3 s after the key went down"
  sleep 0.5 # The fade is over.
  pair_picture dictating
  wait "$key"
  until_n 30 pair_done_over "$was" || say "#   run 2l: the dictation over the card not done in 30 s"
  fx "clear"
  clear_pill
}
if [ "$agent_up" = 1 ] && picture_wanted agent_card_picture; then
  if HYPERME_NO_WALKTHROUGH=1 start_app run2l-picture "$pair_scenario"; then
    mkdir -p "$pair"
    sleep "$SETTLED_S" # #1221
    clear_pill
    pair_pictures
  else
    say "#   run 2l: no pictures: the rig build's driver did not answer in 60 s"
  fi
  stop
fi

# --- Run 2i: a real ⇧↵ includes the selected text (#1567) ---------------------------------------

# A command that may mean the selected text ("that") is not understood, so its card offers "Include
# the selected text" and holds ⇧↵ with the fixture in front. A real ⇧↵ sends the text; before it no
# request had it, and the fixture never gets the key.
data_dir="$work/run2i/data"
mkdir -p "$work/run2i"
include_sent=""
returns_seen() { grep -c '^keydown code=36$' "$flog" || true; }
if HYPERME_NO_WALKTHROUGH=1 start_app run2i "data_dir = \"$data_dir\"
logs_dir = \"$work/run2i/logs\"
selection = \"$SELECTED_TEXT\"
[speech]
transcript = \"hyper add a task to $SELECTED_LOST\"
delay_ms = 120
[cleanup]
text = \"Add a task to $SELECTED_LOST.\"
[[commands]]
when = \"$SELECTED_LOST\"
tool = \"just_dictation\"
arguments = '{}'"; then
  sleep "$SETTLED_S" # #1221
  clear_pill
  front
  rig_post /rig/press > "$work/run2i/press.json" 2>&1
  # shellcheck disable=SC2329 # called through until_n
  include_offered() { page_has pill "$INCLUDE_SELECTED"; }
  if until_n 60 include_offered; then
    pill_text > "$work/run2i/card.txt" 2>&1
    include_sent=$(asked_with "$SELECTED_LOST" selection)
    before=$(returns_seen)
    sleep 1 # A card leaves the ⇧↵ of its first half second to the app in front.
    "$gesture" key shift_return hid > "$work/run2i/key.txt" 2>&1 || true
    until_n 20 was_asked_with_it "$SELECTED_LOST" || say "#   run 2i: no request with the selected text 20 s after ⇧↵: $(pill_text)"
    include_sent="$include_sent $(asked_with "$SELECTED_LOST" selection) $(($(returns_seen) - before))"
  else
    say "#   run 2i: no card offering the selected text in 60 s: $(pill_text)"
  fi
else
  say "#   run 2i: the rig build's driver did not answer in 60 s"
fi
stop
report_check shift_return_includes_the_selected_text include_key_verdict "$include_sent"
data_dir=""

# --- Run 3: the soak (AC-8b-1), then idle (design 9) and the budget report (design 4.1) ----------

traced_soak=""
kib_5th=""
kib_30th=""
idle_kib=""
idle_cpu=""
budgets_json="$work/run3/budgets.json"
budgets_exit=""
if [ "$soak" = 1 ]; then
  soak_keys=""
  for i in $(seq 0 $((SOAK_DICTATIONS - 1))); do
    soak_keys="$soak_keys
[[keys]]
at_ms = $((first_ms + SOAK_GAP_MS * i))
hold_ms = 1600"
  done
  front
  mkdir -p "$work/run3"
  data_dir="$work/run3/data"
  if start_app run3 "data_dir = \"$data_dir\"
logs_dir = \"$work/run3/logs\"
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\"
$soak_keys"; then
    started=$(date +%s)
    for n in 5 "$SOAK_DICTATIONS"; do
      deadline=$((started + (first_ms + SOAK_GAP_MS * (n - 1)) / 1000 + 40))
      got=""
      while [ "$(date +%s)" -le "$deadline" ]; do
        got=$(done_count)
        if is_count "$got" && [ "$got" -ge "$n" ]; then break; fi
        sleep 1
      done
      if is_count "$got" && [ "$got" -ge "$n" ]; then
        sleep 3
        if [ "$n" = 5 ]; then kib_5th=$(app_kib 5th); else kib_30th=$(app_kib 30th); fi
      else
        say "#   soak: dictation $n not in the history by its deadline"
      fi
    done
    traced_soak=$(sql "SELECT count(DISTINCT d.id) FROM trace t JOIN dictations d ON d.id = t.history_id WHERE d.state = 'done' AND d.text = '$cleaned'")
    # Idle: half a minute to settle, then a minute's processor time and the footprint.
    sleep "$IDLE_SETTLE_S"
    # The processes found before the window opens, so finding them is not inside it.
    idle_pids=$(app_pids | tr '\n' ' ')
    # shellcheck disable=SC2086 # one argument per pid
    cpu_before=$(hm_cpu_seconds $idle_pids)
    sleep "$IDLE_SAMPLE_S"
    # shellcheck disable=SC2086
    cpu_after=$(hm_cpu_seconds $idle_pids)
    # No process found is no reading, never 0% (review of PR 1004).
    if [ -n "${idle_pids// /}" ]; then
      idle_cpu=$(idle_cpu_pct "$cpu_before" "$cpu_after" "$IDLE_SAMPLE_S")
    fi
    idle_kib=$(app_kib idle)
    stop
    # The run's own traces as a day: --now-ms a day ahead makes today the one whole day read.
    if tool=$(hm_quality_tool); then
      budgets_exit=0
      "$tool" budgets --db "$data_dir/history/history.sqlite3" --days 1 --utc-offset +0000 \
        --now-ms $(( ($(date +%s) + 86400) * 1000 )) --require key_down --json "$budgets_json" \
        --out "$work/run3/budgets.md" > /dev/null 2>&1 || budgets_exit=$?
    else
      say "#   no hyperme-quality build for the budget report"
    fi
  else
    say "#   run 3: the rig build's driver did not answer in 60 s"
  fi
  data_dir=""
elif check_wanted soak; then
  say "#   the retry leaves out the soak, idle and the budget report (design 9)"
fi
if [ "$soak" = 1 ]; then
  report_check soak soak_verdict "$traced_soak" "$kib_5th" "$kib_30th" "$(crash_count)"
  report_check idle idle_verdict "$idle_kib" "$idle_cpu"
  report_check budgets budgets_verdict "$budgets_json" "$budgets_exit"
else
  for t in $RETRY_LEAVES_OUT; do report_left_out "$t"; done
fi

# --- Run 4: meetings with macOS's own streams (#1630) -----------------------------------------------

# Last: it takes the sound devices for itself.
meetings_with_real_streams
report_check nothing_recorded_before_yes nothing_before_yes_verdict "$work/real-streams"
report_check each_side_in_its_own_file own_file_verdict "$work/real-streams"
report_check dictation_inside_a_meeting dictation_inside_verdict "$work/real-streams"
report_check stops_after_hang_up after_hang_up_verdict "$work/real-streams"
report_check killed_while_recording killed_recording_verdict "$work/real-streams"
# The last of all: it holds the Mac's sound service.
meeting_gets_its_sound_back
report_check lost_sound_comes_back lost_sound_verdict "$work/real-freeze"
fx quit
finish
