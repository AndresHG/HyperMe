#!/bin/bash
# shellcheck disable=SC2329,SC2154 # checks are called through until_n; the caller sets the run's variables
# Spec 671 AC-28: the end-to-end run's helpers, checks and tests, sourced by scripts/rig-e2e.sh,
# which sets the run's variables (base, session, work, tap, pid, binary, cleaned, question,
# baseline) and starts the app. scripts/test-rig-e2e.sh sources it too, with stand-ins for the
# driver, to prove offline that a wait times out as a failure, that a test whose app shows
# nothing prints `not ok`, and that a run that did not report each test exactly once is red.
#
# It starts nothing and posts nothing by itself: only scripts/rig-e2e.sh and scripts/rig-live.sh,
# behind their guards, run it against an app (the live job uses its helpers and `tally`).

# The tests, in the order they run; each is a function of this name that prints its one line.
tests="a_dictation_reaches_history home_opens_once a_setting_reaches_the_config a_typed_question_reaches_chat restart_quits_a_test_copy"
# A wait's step in seconds; the self-test sets 0.
tick=${RIG_E2E_TICK:-0.5}
failures=0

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
    if [ -n "$got" ] && [ "$got" != null ] && [ "$(echo "$got" | jq -r '.pending // false' 2> /dev/null)" != true ]; then
      echo "$got"
      return
    fi
    sleep "$tick"
  done
  echo '{"pending":true}'
}
# Every window of the app the driver sees (a handle is a window's label).
windows() { wd GET "/session/$session/window/handles" | jq '.value | if type == "array" then length else -1 end'; }
home_is_open() { wd GET "/session/$session/window/handles" | jq -e '.value | if type == "array" then index("home") != null else false end' > /dev/null; }
home_is_closed() { ! home_is_open; }
# until_n <seconds> <command...>: runs the command every half second until it succeeds; fails
# when it never did.
until_n() {
  local limit=$(($1 * 2))
  shift
  for _ in $(seq 1 "$limit"); do
    "$@" && return 0
    sleep "$tick"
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
# sql <query>: one value from the scenario's history store, read-only; empty when there is none.
sql() {
  # data_dir: the run's data folder, when a script starts more than one app (scripts/rig-live.sh).
  local db="${data_dir:-$work/data}/history/history.sqlite3"
  [ -f "$db" ] && sqlite3 "file:$db?mode=ro" "$1" 2> /dev/null
}

# stop: ends the driver's session and the app this run started, by its pid only (shared with
# scripts/rig-live.sh).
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

# The checks the tests wait on.
in_history_db() {
  [ "$(sql "SELECT count(*) FROM dictations WHERE state = 'done' AND text = '$cleaned'")" -ge 1 ] 2> /dev/null
}
on_history() {
  [ "$(js home "return location.hash.startsWith('#history')")" = true ] && page_has home "$cleaned"
}
settings_open() { [ "$(js home "return !!document.querySelector('.settings')")" = true ]; }
privacy_selects() { [ "$(js home "return document.querySelectorAll('#privacy select').length >= 2")" = true ]; }
set_in_config() { grep -Eq '^retention_days = "unlimited"' "$work/data/config.toml" 2> /dev/null; }
chat_shows() {
  [ "$(js home "return location.hash.startsWith('#chat')")" = true ] \
    && page_has home "what is a leap year?" && page_has home "$cleaned"
}
# M-9's own checks: the thread's question and its title (its own, or its first question, as Chat
# shows it) start with the question and not with the name.
asked_without_the_name() { # thread
  local q t
  q=$(sql "SELECT lower(question) FROM chat_turns WHERE thread_id = $1 ORDER BY id LIMIT 1")
  t=$(sql "SELECT lower(coalesce(t.title, (SELECT question FROM chat_turns WHERE thread_id = t.id ORDER BY id LIMIT 1)))
    FROM chat_threads t WHERE t.id = $1")
  case "$q" in "what is a leap year"*) ;; *) return 1 ;; esac
  case "$t" in "what is a leap year"*) ;; *) return 1 ;; esac
}
banner() { [ "$(js home "return !!document.querySelector('#banner button.main')")" = true ]; }
gone() { [ -n "$pid" ] && ! kill -0 "$pid" 2> /dev/null; }

# AC-28: the scripted press dictates through the stand-ins; the store and the History page show it.
a_dictation_reaches_history() {
  if until_n 90 in_history_db; then
    open_home history
    if until_n 15 on_history; then
      ok "a_dictation_reaches_history"
    else
      not_ok "a_dictation_reaches_history" "in the store, not on the History page: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
    fi
  else
    not_ok "a_dictation_reaches_history" "no done dictation with the cleaned text in the history store"
  fi
  if home_is_open; then gone_home; fi
}

# AC-28: Home asked for twice at once is one more window than before; closed through the
# window's own close, it is gone again; twice over.
home_opens_once() {
  local steps=""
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
    if until_n 10 settings_open; then steps="$steps settings"; else steps="$steps no-settings"; fi
    if close_home; then steps="$steps closed $(($(windows) - baseline))"; else steps="$steps not-closed"; fi
  done
  if [ "$steps" = " open 1 settings closed 0 open 1 settings closed 0" ]; then
    ok "home_opens_once"
  else
    not_ok "home_opens_once" "windows beyond the $baseline before Home, after each step:$steps; open now: $(wd GET "/session/$session/window/handles" | jq -c '.value')"
  fi
  if home_is_open; then gone_home; fi
}

# AC-28: a setting changed in the page reaches the scenario's config.toml.
a_setting_reaches_the_config() {
  open_home home
  js home "window.openSettings('privacy'); return true" > /dev/null
  until_n 10 privacy_selects
  js home "const s = document.querySelector('#privacy select'); s.value = 'unlimited';
    s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
  if until_n 10 set_in_config; then
    ok "a_setting_reaches_the_config"
  else
    not_ok "a_setting_reaches_the_config" "config.toml says: $(grep -E '^retention_days' "$work/data/config.toml" 2> /dev/null)"
  fi
  gone_home
}

# M-9 of docs/results/0-3-1-hands-on-steps.md, typed in the quick sheet's box: a question after
# the name is asked in Chat without the name, in the store and on the page; the answer is the
# cleanup stand-in's words.
a_typed_question_reaches_chat() {
  local asked thread
  invoke ask sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$question" '$t')}"
  asked=$(answer ask)
  thread=$(echo "$asked" | jq -r '.ok.thread // empty' 2> /dev/null)
  if ! [[ "$thread" =~ ^[0-9]+$ ]]; then
    not_ok "a_typed_question_reaches_chat" "the box answered: $asked"
    return
  fi
  invoke pop sheet_pop_out "{\"tab\":\"chat\",\"thread\":$thread}"
  answer pop > /dev/null
  until_n 10 home_is_open
  if ! asked_without_the_name "$thread"; then
    not_ok "a_typed_question_reaches_chat" "thread $thread's question and title in the store: $(sql "SELECT question FROM chat_turns WHERE thread_id = $thread") | $(sql "SELECT title FROM chat_threads WHERE id = $thread")"
  elif until_n 15 chat_shows && ! page_has home "Hyper, what is"; then
    ok "a_typed_question_reaches_chat"
  else
    not_ok "a_typed_question_reaches_chat" "thread $thread; Chat page: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
  fi
  gone_home
}

# M-14: a setting saved shows "Restart HyperMe"; its button quits a test copy, which does not
# start again (#750). Last, since it ends the app.
restart_quits_a_test_copy() {
  local code again
  open_home home
  js home "window.openSettings('privacy'); return true" > /dev/null
  until_n 10 privacy_selects
  js home "const s = document.querySelectorAll('#privacy select')[1]; s.value = 'unlimited';
    s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
  if ! until_n 10 banner; then
    not_ok "restart_quits_a_test_copy" "no Restart HyperMe after a setting was saved"
    return
  fi
  js home "document.querySelector('#banner button.main').click(); return true" > /dev/null
  if ! until_n 15 gone; then
    not_ok "restart_quits_a_test_copy" "still running 15 s after Restart HyperMe"
    return
  fi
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
}

# tally: each listed test reported exactly once, as `ok` or `not ok`; one missing or reported
# twice is a failure of its own. A run with no test, or a test left out, is red.
tally() {
  local t n
  for t in $tests; do
    n=$(grep -cE "^(not )?ok $t\$" "$tap")
    if [ "$n" -ne 1 ]; then not_ok "$t" "reported $n times, not once"; fi
  done
}
