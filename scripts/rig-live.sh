#!/bin/bash
# Spec 671 AC-29, AC-30 (slice 8a, design 9): the live job. On a GitHub-hosted macOS runner, a
# rig build dictates into a fixture app in front while a helper posts real gestures at the
# bubble, and the fixture's own log says whether it kept the front and its selection.
#
#   bash scripts/rig-live.sh <rig build with the driver> <fixture> <gesture helper> <work folder>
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
#      the bubble shown, a click on it (the quick sheet opens), Escape (it closes);
#   2. one spoken question: an answer card shown, then Escape (it is dismissed).
# Writes <work>/live.tap for scripts/rig-ledger.sh (`# live`, one line per check of
# rig/live-checks.txt, `# exit N` last), so its checks are named `live::<check>`. Exits non-zero
# when any check is not ok or a listed check did not report exactly once (AC-29). The decisions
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

if [ $# -ne 4 ]; then
  echo "usage: bash scripts/rig-live.sh <rig build with the driver> <fixture> <gesture helper> <work folder>" >&2
  exit 2
fi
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
echo "# live" > "$tap"
checks="$root/rig/live-checks.txt"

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
fx() { echo "$*" >> "$ctl"; }
# The selection of a state line already written, `loc,len`.
sel_of() { grep "^state $1 " "$flog" | tail -1 | sed -n 's/.* sel=\([^ ]*\).*/\1/p'; }
secure_of() { grep "^state $1 " "$flog" | tail -1 | sed -n 's/.* secure=\([0-9]*\).*/\1/p'; }
done_count() { # the scenario's done dictations with the cleaned text, or empty when unreadable
  sql "SELECT count(*) FROM dictations WHERE state = 'done' AND text = '$cleaned'"
}
# shellcheck disable=SC2329 # called through until_n
sheet_open() { [ "$(js pill "return !!document.getElementById('sheet')")" = true ]; }
# shellcheck disable=SC2329
sheet_closed() { ! sheet_open; }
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

finish() {
  stop
  [ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null
  [ -n "$tone_pid" ] && kill "$tone_pid" 2> /dev/null
  live_close "$checks"
  if [ "$failures" -ne 0 ]; then
    echo "--- the app's output (last 40 lines) ---" >&2
    tail -40 "$work"/app*.out >&2
    exit 1
  fi
  exit 0
}
trap 'stop; [ -n "$fixture_pid" ] && kill "$fixture_pid" 2> /dev/null; [ -n "$tone_pid" ] && kill "$tone_pid" 2> /dev/null' EXIT

# start_app <name> <scenario text>: starts the rig build with its scenario and the driver's
# session; fails when the driver did not answer in 60 s.
start_app() {
  echo "$2" > "$work/$1.toml"
  # HYPERME_DEV_KEYS=1: a test copy holds the card and sheet keys (Escape) only with it (#845);
  # this script runs only on a hosted runner, where no other HyperMe listens (review 2 of PR 959).
  HYPERME_DEV_KEYS=1 HYPERME_RIG="$work/$1.toml" TAURI_WEBDRIVER_PORT=$port "$binary" > "$work/app-$1.out" 2>&1 &
  pid=$!
  # shellcheck disable=SC2329 # called through until_n
  ready() { wd GET /status | jq -e '.value.ready == true' > /dev/null 2>&1; }
  until_n 60 ready || return 1
  session=$(wd POST /session '{"capabilities":{}}' | jq -r '.value.sessionId // empty')
  [ -n "$session" ]
}
# front: a real click in the fixture's text field, so it is in front and key whatever the app's
# start did, then the caret at the end of its text.
front() {
  local field
  field=$(sed -n 's/^ready .* field=\([0-9-]*\),\([0-9-]*\),\([0-9]*\),\([0-9]*\).*/\1 \2 \3 \4/p' "$flog" | head -1)
  # shellcheck disable=SC2086 # four numbers
  set -- $field
  "$gesture" click $(($1 + $3 / 2)) $(($2 + $4 / 2))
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
(while :; do afplay "$work/tone.wav" || exit; done) &
tone_pid=$!
input=$(SwitchAudioSource -c -t input 2> /dev/null)
output=$(SwitchAudioSource -c -t output 2> /dev/null)
if [ "$input" = "BlackHole 2ch" ] && [ "$output" = "BlackHole 2ch" ] && kill -0 "$tone_pid" 2> /dev/null; then
  ok virtual_input
else
  not_ok virtual_input "input '$input', output '$output', tone $(kill -0 "$tone_pid" 2> /dev/null && echo playing || echo stopped)"
fi

# --- Run 1: dictations, the secure field, the bubble and the quick sheet ----------------------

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
"$fixture" "$flog" "$ctl" > "$work/fixture.out" 2>&1 &
fixture_pid=$!
# shellcheck disable=SC2329 # called through until_n
fixture_ready() { grep -q '^ready ' "$flog" 2> /dev/null; }
if ! until_n 20 fixture_ready; then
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
  swift "$root/scripts/rig-windows.swift" list > "$work/windows.tsv" 2> /dev/null
  bubble_centre "$work/windows.tsv" "$pid" > /dev/null
}
if until_n 30 bubble_up; then
  bubble=$(bubble_centre "$work/windows.tsv" "$pid")
  moment bubble_shown "$held"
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
    break
  fi
  sleep 0.3
done
sleep 3
fx "state secure"
sleep 1
after=$(recorded_count)
if why=$(secure_verdict "$notice" "$(secure_of secure)" "$before" "$after"); then
  ok secure_field_is_silent
else
  not_ok secure_field_is_silent "$why"
fi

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
sleep 1
clip_after=$(pbpaste 2> /dev/null)
if why=$(paste_verdict "$work/value.txt" "$cleaned" "$seen" "$clip_before" "$clip_after"); then
  ok paste_lands
else
  not_ok paste_lands "$why"
fi

# Evidence, not a verdict: how each dictation ended (pasted or only copied), for a paste that
# never lands.
sql "SELECT outcome, count(*) FROM trace GROUP BY outcome" > "$work/outcomes.txt" 2>&1 || true

traced=$(sql "SELECT count(DISTINCT d.id) FROM trace t JOIN dictations d ON d.id = t.history_id WHERE d.state = 'done' AND d.text = '$cleaned'")
if why=$(traced_verdict "$traced"); then
  ok dictations_traced
else
  not_ok dictations_traced "$why"
fi
fx "mark unwatch"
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
  fx "mark unwatch"
  printf 'card_shown -\ncard_dismissed -\n' >> "$expect"
  say "#   run 2: the rig build's driver did not answer in 60 s"
fi

if why=$(focus_verdict "$flog" "$expect" "$fixture_pid_logged"); then
  ok focus_stays
else
  not_ok focus_stays "$why"
fi
fx quit
finish
