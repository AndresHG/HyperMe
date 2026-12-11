#!/bin/bash
# shellcheck disable=SC2329 # the checks are functions called through until_n
# Spec 671 AC-28 (slice 7): drives a rig build end to end on a GitHub-hosted macOS runner, through
# the embedded WebDriver server of its two driver plugins (tauri-plugin-wdio-webdriver), with curl
# over the W3C endpoints as the probe did (rig/probe/run-driver.sh); no Node.
#
#   bash scripts/rig-e2e.sh <rig build with the driver> <work folder>
#
# The build is `cargo build -p hyperme-app --features rig,custom-protocol` with
# TAURI_CONFIG="$(cat app/src-tauri/rig/tauri.rig.json)". It starts with a scenario (rig.rs): its
# own folders, speech and cleanup on loopback stand-ins, the Keychain in memory, one scripted key
# press; the driver is registered only under that scenario. Writes <work folder>/e2e.tap for
# scripts/rig-ledger.sh (`# e2e`, one line per test, `# exit N` last), so its tests are named
# `e2e::<test>`, and prints the same lines. Exits non-zero when any test is not ok.
#
# What it drives: the pages, as the app's own code does (Tauri commands invoked from the pill's
# page, `window.openSettings`, a `change` event on a select, a button's `click()`). That click is
# one synthetic event: no pointer, no native menu, no key the app sees from the system; those are
# layer 6's (slice 8).
#
# Refuses to run anywhere but a GitHub-hosted macOS runner (AC-27, rig/probe/guard.sh), and the
# rig build itself refuses too.
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd -P)
# shellcheck source=rig/probe/guard.sh
. "$root/rig/probe/guard.sh"
rig_hosted_guard scripts/rig-e2e.sh

if [ $# -ne 2 ]; then
  echo "usage: bash scripts/rig-e2e.sh <rig build with the driver> <work folder>" >&2
  exit 2
fi
# Absolute, as a restart would start it (current_exe), so the Restart test can look for it.
binary="$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")"
mkdir -p "$2"
work=$(cd "$2" && pwd -P)
# #820: an installed HyperMe reached by any path refuses to start.
export HYPERME_REQUIRE_TEST_COPY=1

# A port of this run's own, so another server on a fixed port cannot answer for the driver.
port=$((20000 + RANDOM % 20000))
base="http://127.0.0.1:$port"
transcript="remind me to water the plants on friday"
cleaned="Remind me to water the plants on Friday."
question="Hyper, what is a leap year?"
tap="$work/e2e.tap"
tests="a_dictation_reaches_history home_opens_once a_setting_reaches_the_config a_typed_question_reaches_chat restart_quits_a_test_copy"
failures=0
pid=""
session=""

echo "# e2e" > "$tap"
say() { echo "$1" | tee -a "$tap"; }
ok() { say "ok $1"; }
# not_ok <test> [why]: the why goes on a comment line of its own, so the test keeps its name.
not_ok() {
  say "not ok $1"
  if [ -n "${2:-}" ]; then say "#   $(echo "$2" | tr '\n' ' ')"; fi
  failures=$((failures + 1))
}

wd() { # method path [json]
  curl -s --max-time 30 -X "$1" -H 'Content-Type: application/json' ${3:+-d "$3"} "$base$2"
}
# js <window> <script>: runs a script in that window's page; prints its value as JSON.
js() {
  wd POST "/session/$session/window" "{\"handle\":\"$1\"}" > /dev/null
  wd POST "/session/$session/execute/sync" "$(jq -cn --arg s "$2" '{script: $s, args: []}')" | jq -c '.value'
}
# invoke <slot> <command> <args json>: calls a Tauri command from the pill's page, as the page
# itself does, without waiting; its answer is read from <slot> with `answer`.
invoke() {
  js pill "window.__rig = window.__rig || {}; window.__rig['$1'] = {pending: true};
    window.__TAURI__.core.invoke('$2', $3)
      .then(v => window.__rig['$1'] = {ok: v === undefined ? null : v})
      .catch(e => window.__rig['$1'] = {err: String(e)}); return true" > /dev/null
}
answer() { # slot -> its answer as JSON once in, or {"pending":true} after 30 s
  local got
  for _ in $(seq 1 60); do
    got=$(js pill "return (window.__rig || {})['$1'] || null")
    if [ -n "$got" ] && [ "$got" != null ] && [ "$(echo "$got" | jq -r '.pending // false')" != true ]; then
      echo "$got"
      return
    fi
    sleep 0.5
  done
  echo '{"pending":true}'
}
# Every window of the app the driver sees (a handle is a window's label).
windows() { wd GET "/session/$session/window/handles" | jq '.value | if type == "array" then length else -1 end'; }
home_is_open() { wd GET "/session/$session/window/handles" | jq -e '.value | index("home") != null' > /dev/null; }
home_is_closed() { ! home_is_open; }
# until_n <seconds> <command...>: runs the command every half second until it succeeds.
until_n() {
  local limit=$(($1 * 2))
  shift
  for _ in $(seq 1 "$limit"); do
    "$@" && return 0
    sleep 0.5
  done
  return 1
}
open_home() { # a place's kind: home or history
  invoke open "sheet_review" "{\"place\":{\"kind\":\"$1\"}}"
  answer open > /dev/null
  until_n 10 home_is_open
}
# Closes Home with the W3C close-window call, which runs the window's own close (its
# CloseRequested listeners). Fails when Home is still open after 5 s.
close_home() {
  wd POST "/session/$session/window" '{"handle":"home"}' > /dev/null
  wd DELETE "/session/$session/window" > "$work/close.json"
  until_n 5 home_is_closed
}
# For the steps after the window test: whatever its close did, nothing later depends on it.
gone_home() {
  close_home || js home "window.__TAURI__.window.getCurrentWindow().destroy(); return true" > /dev/null
}
page_has() { # window text, case ignored
  [ "$(js "$1" "return document.body.innerText.toLowerCase().includes($(jq -n --arg t "$2" '$t | ascii_downcase'))")" = true ]
}
stop() {
  if [ -n "$session" ]; then wd DELETE "/session/$session" > /dev/null 2>&1; fi
  session=""
  if [ -n "$pid" ] && kill -0 "$pid" 2> /dev/null; then
    kill "$pid"
    for _ in $(seq 1 100); do
      kill -0 "$pid" 2> /dev/null || break
      sleep 0.1
    done
    kill -9 "$pid" 2> /dev/null
  fi
  pid=""
}
trap stop EXIT
finish() {
  stop
  say "# exit $failures"
  if [ "$failures" -ne 0 ]; then
    echo "--- the app's output (last 40 lines) ---" >&2
    tail -40 "$work/app.out" >&2
    exit 1
  fi
  exit 0
}

# The press comes 20 s after the start, before any window is opened, so nothing of the app's own
# is in front when its words are pasted.
cat > "$work/scenario.toml" << EOF
data_dir = "$work/data"
logs_dir = "$work/logs"
[speech]
transcript = "$transcript"
delay_ms = 120
[cleanup]
text = "$cleaned"
[[keys]]
at_ms = 20000
hold_ms = 1600
EOF

HYPERME_RIG="$work/scenario.toml" TAURI_WEBDRIVER_PORT=$port "$binary" > "$work/app.out" 2>&1 &
pid=$!
ready() { wd GET /status | jq -e '.value.ready == true' > /dev/null 2>&1; }
if ! until_n 60 ready; then
  for t in $tests; do not_ok "$t" "not run: the driver's server did not answer in 60 s"; done
  finish
fi
session=$(wd POST /session '{"capabilities":{}}' | jq -r '.value.sessionId // empty')
pill_up() { [ "$(js pill "return document.readyState")" = '"complete"' ]; }
until_n 30 pill_up || say "#   the pill's page did not say complete in 30 s"
baseline=$(windows)
say "#   windows before Home: $baseline"

# AC-28: the scripted press dictates through the stand-ins; the store and the History page show it.
history="$work/data/history/history.sqlite3"
in_history_db() {
  [ -f "$history" ] && [ "$(sqlite3 "file:$history?mode=ro" \
    "SELECT count(*) FROM dictations WHERE state = 'done' AND text = '$cleaned'" 2> /dev/null || echo 0)" -ge 1 ]
}
on_history() {
  [ "$(js home "return location.hash.startsWith('#history')")" = true ] && page_has home "$cleaned"
}
if until_n 90 in_history_db; then
  open_home history
  if until_n 15 on_history; then
    ok "a_dictation_reaches_history"
  else
    not_ok "a_dictation_reaches_history" "in the store, not on the History page: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
  fi
else
  not_ok "a_dictation_reaches_history" "no done dictation with the cleaned text in $history"
fi
if home_is_open; then gone_home; fi

# AC-28: Home asked for twice at once is one more window than before; closed through the
# window's own close, it is gone again; twice over.
steps=""
for _ in 1 2; do
  invoke first sheet_review '{"place":{"kind":"home"}}'
  invoke second sheet_review '{"place":{"kind":"home"}}'
  answer first > /dev/null
  answer second > /dev/null
  until_n 10 home_is_open
  steps="$steps open $(($(windows) - baseline))"
  # The open that lost the race must not have torn down Home's state (home.rs, a failed build
  # runs `closed`): Settings, part of Home's page, still opens in it.
  js home "window.openSettings('general'); return true" > /dev/null
  settings_open() { [ "$(js home "return !!document.querySelector('.settings')")" = true ]; }
  if until_n 10 settings_open; then steps="$steps settings"; else steps="$steps no-settings"; fi
  if close_home; then steps="$steps closed $(($(windows) - baseline))"; else steps="$steps not-closed"; fi
done
if [ "$steps" = " open 1 settings closed 0 open 1 settings closed 0" ]; then
  ok "home_opens_once"
else
  not_ok "home_opens_once" "windows beyond the $baseline before Home, after each step:$steps; open now: $(wd GET "/session/$session/window/handles" | jq -c '.value')"
fi
if home_is_open; then gone_home; fi

# AC-28: a setting changed in the page reaches the scenario's config.toml.
config="$work/data/config.toml"
open_home home
js home "window.openSettings('privacy'); return true" > /dev/null
privacy_selects() { [ "$(js home "return document.querySelectorAll('#privacy select').length >= 2")" = true ]; }
until_n 10 privacy_selects
js home "const s = document.querySelector('#privacy select'); s.value = 'unlimited';
  s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
set_in_config() { grep -Eq '^retention_days = "unlimited"' "$config"; }
if until_n 10 set_in_config; then
  ok "a_setting_reaches_the_config"
else
  not_ok "a_setting_reaches_the_config" "config.toml says: $(grep -E '^retention_days' "$config" 2> /dev/null)"
fi
gone_home

# M-9 of docs/results/0-3-1-hands-on-steps.md, typed in the quick sheet's box: a question after
# the name is asked in Chat without the name; the answer is the cleanup stand-in's words.
invoke ask sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$question" '$t')}"
asked=$(answer ask)
thread=$(echo "$asked" | jq -r '.ok.thread // empty')
if [ -n "$thread" ]; then
  invoke pop sheet_pop_out "{\"tab\":\"chat\",\"thread\":$thread}"
  answer pop > /dev/null
  until_n 10 home_is_open
  chat_shows() {
    [ "$(js home "return location.hash.startsWith('#chat')")" = true ] \
      && page_has home "what is a leap year?" && page_has home "$cleaned"
  }
  if until_n 15 chat_shows && ! page_has home "Hyper, what is"; then
    ok "a_typed_question_reaches_chat"
  else
    not_ok "a_typed_question_reaches_chat" "thread $thread; Chat page: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
  fi
  gone_home
else
  not_ok "a_typed_question_reaches_chat" "the box answered: $asked"
fi

# M-14: a setting saved shows "Restart HyperMe"; its button quits a test copy, which does not
# start again (#750). Last, since it ends the app.
open_home home
js home "window.openSettings('privacy'); return true" > /dev/null
until_n 10 privacy_selects
js home "const s = document.querySelectorAll('#privacy select')[1]; s.value = 'unlimited';
  s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
banner() { [ "$(js home "return !!document.querySelector('#banner button.main')")" = true ]; }
if until_n 10 banner; then
  js home "document.querySelector('#banner button.main').click(); return true" > /dev/null
  gone() { ! kill -0 "$pid" 2> /dev/null; }
  if until_n 15 gone; then
    # The app is this script's child: a quit ends with 0, a crash or a signal does not.
    wait "$pid"
    code=$?
    pid=""
    session=""
    sleep 5
    # A restart would start the same binary again; only this run's binary is looked for.
    again=$(pgrep -f "^$binary" | tr '\n' ' ')
    if [ "$code" -ne 0 ]; then
      not_ok "restart_quits_a_test_copy" "it ended with status $code, not a quit"
    elif [ -z "$again" ]; then
      ok "restart_quits_a_test_copy"
    else
      not_ok "restart_quits_a_test_copy" "it quit, then started again: pids $again"
      # shellcheck disable=SC2086 # one word per pid
      kill $again 2> /dev/null
    fi
  else
    not_ok "restart_quits_a_test_copy" "still running 15 s after Restart HyperMe"
  fi
else
  not_ok "restart_quits_a_test_copy" "no Restart HyperMe after a setting was saved"
fi

finish
