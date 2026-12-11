#!/bin/bash
# shellcheck disable=SC2329 # the checks are functions called through until_n
# Spec 671 AC-28 (slice 7): drives a rig build end to end on a GitHub-hosted macOS runner, through
# the embedded WebDriver server of its two driver plugins (tauri-plugin-wdio-webdriver), with curl
# over the W3C endpoints as the probe did (rig/probe/run-driver.sh); no Node.
#
#   bash scripts/rig-e2e.sh <rig build with the driver> <work folder>
#
# The build is `cargo build -p hyperme-app --features rig,custom-protocol` with
# TAURI_CONFIG="$(cat app/src-tauri/rig/tauri.rig.json)", which grants the driver's permissions.
# It starts with a scenario (rig.rs): its own folders, speech and cleanup on loopback stand-ins,
# the Keychain in memory, and one scripted key press. Writes <work folder>/e2e.tap for
# scripts/rig-ledger.sh (`# e2e`, one line per test, `# exit N` last), so its tests are named
# `e2e::<test>`, and prints the same lines. Exits non-zero when any test is not ok.
#
# What it drives: the pages, as the app's own code does (Tauri commands invoked from the pill's
# page, `window.openSettings`, a `change` event on a select). A click here would be one synthetic
# event: no pointer, no native menu, no key the app sees from the system; those are layer 6's
# (slice 8).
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
binary=$1
mkdir -p "$2"
work=$(cd "$2" && pwd -P)
# #820: an installed HyperMe reached by any path refuses to start.
export HYPERME_REQUIRE_TEST_COPY=1

port=4445
base="http://127.0.0.1:$port"
transcript="remind me to water the plants on friday"
cleaned="Remind me to water the plants on Friday."
question="Hyper, what is a leap year?"
tap="$work/e2e.tap"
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
# invoke <command> <args json>: calls a Tauri command from the pill's page, as the page itself
# does; its answer is read with `answer`.
invoke() {
  js pill "window.__rig = window.__rig || {}; window.__rig['$1'] = {pending: true};
    window.__TAURI__.core.invoke('$1', $2)
      .then(v => window.__rig['$1'] = {ok: v === undefined ? null : v})
      .catch(e => window.__rig['$1'] = {err: String(e)}); return true" > /dev/null
}
answer() { # command -> its answer as JSON once in, or {"pending":true} after 30 s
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
homes() { wd GET "/session/$session/window/handles" | jq '[.value[]? | select(. == "home")] | length'; }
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
homes_are() { [ "$(homes)" = "$1" ]; }
open_home() { # a place's kind: home or history
  invoke sheet_review "{\"place\":{\"kind\":\"$1\"}}"
  answer sheet_review > /dev/null
}
# Closes Home with the W3C close-window call; if that left it open, destroys it from its page, as
# Home's own Discard does, and says so in the report.
close_home() {
  wd POST "/session/$session/window" '{"handle":"home"}' > /dev/null
  wd DELETE "/session/$session/window" > "$work/close.json"
  if ! until_n 5 homes_are 0; then
    js home "window.__TAURI__.window.getCurrentWindow().destroy(); return true" > /dev/null
    say "#   Home did not close on the W3C close call; it was destroyed from its page"
    until_n 5 homes_are 0
  fi
}
page_has() { # window text
  [ "$(js "$1" "return document.body.innerText.includes($(jq -n --arg t "$2" '$t'))")" = true ]
}
stop() {
  if [ -n "$session" ]; then wd DELETE "/session/$session" > /dev/null 2>&1; fi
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

cat > "$work/scenario.toml" << EOF
data_dir = "$work/data"
logs_dir = "$work/logs"
[speech]
transcript = "$transcript"
delay_ms = 120
[cleanup]
text = "$cleaned"
[[keys]]
at_ms = 45000
hold_ms = 1600
EOF

HYPERME_RIG="$work/scenario.toml" TAURI_WEBDRIVER_PORT=$port "$binary" > "$work/app.out" 2>&1 &
pid=$!
ready() { wd GET /status | jq -e '.value.ready == true' > /dev/null 2>&1; }
if ! until_n 60 ready; then
  for t in home_opens_once a_setting_reaches_the_config a_typed_question_reaches_chat a_dictation_reaches_history; do
    not_ok "$t" "not run: the driver's server did not answer in 60 s"
  done
  finish
fi
session=$(wd POST /session '{"capabilities":{}}' | jq -r '.value.sessionId // empty')
pill_up() { [ "$(js pill "return document.readyState")" = '"complete"' ]; }
until_n 30 pill_up || say "#   the pill's page did not say complete in 30 s"

# AC-28: Home asked for twice while open is one window; closed, then opened again: twice over.
counts=""
for _ in 1 2; do
  open_home home
  open_home home
  until_n 10 homes_are 1
  counts="$counts open $(homes)"
  close_home
  counts="$counts closed $(homes)"
done
if [ "$counts" = " open 1 closed 0 open 1 closed 0" ]; then
  ok "home_opens_once"
else
  not_ok "home_opens_once" "windows named home after each step:$counts"
fi

# AC-28: a setting changed in the page reaches the scenario's config.toml.
config="$work/data/config.toml"
open_home home
until_n 10 homes_are 1
js home "window.openSettings('privacy'); return true" > /dev/null
retention_select() { [ "$(js home "return !!document.querySelector('#privacy select')")" = true ]; }
until_n 10 retention_select
js home "const s = document.querySelector('#privacy select'); s.value = 'unlimited';
  s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
set_in_config() { grep -Eq '^retention_days = "unlimited"' "$config"; }
if until_n 10 set_in_config; then
  ok "a_setting_reaches_the_config"
else
  not_ok "a_setting_reaches_the_config" "config.toml says: $(grep -E '^retention_days' "$config" 2> /dev/null)"
fi
close_home

# M-9 of docs/results/0-3-1-hands-on-steps.md, typed in the quick sheet's box: a question after
# the name is asked in Chat without the name; the answer is the cleanup stand-in's words.
invoke sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$question" '$t')}"
asked=$(answer sheet_ask)
thread=$(echo "$asked" | jq -r '.ok.thread // empty')
if [ -n "$thread" ]; then
  invoke sheet_pop_out "{\"tab\":\"chat\",\"thread\":$thread}"
  answer sheet_pop_out > /dev/null
  until_n 10 homes_are 1
  chat_shows() { page_has home "what is a leap year?" && page_has home "$cleaned"; }
  if until_n 15 chat_shows && ! page_has home "Hyper, what is"; then
    ok "a_typed_question_reaches_chat"
  else
    not_ok "a_typed_question_reaches_chat" "thread $thread; Chat page: $(js home 'return document.body.innerText.slice(0, 300)')"
  fi
  close_home
else
  not_ok "a_typed_question_reaches_chat" "the box answered: $asked"
fi

# AC-28: the scripted key press (at 45 s) dictates through the stand-ins; History shows it.
history="$work/data/history/history.sqlite3"
in_history_db() {
  [ -f "$history" ] && [ "$(sqlite3 "file:$history?mode=ro" \
    "SELECT count(*) FROM dictations WHERE state = 'done' AND text = '$cleaned'" 2> /dev/null || echo 0)" -ge 1 ]
}
if until_n 90 in_history_db; then
  open_home history
  until_n 10 homes_are 1
  if until_n 15 page_has home "$cleaned"; then
    ok "a_dictation_reaches_history"
  else
    not_ok "a_dictation_reaches_history" "in the store, not on the History page: $(js home 'return document.body.innerText.slice(0, 300)')"
  fi
else
  not_ok "a_dictation_reaches_history" "no done dictation with the cleaned text in $history"
fi

finish
