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
# The Google ones (spec 975, slice 3) run against the stand-in Google connector the scenario's
# `[google]` starts; the_google_stand_in_saw_nothing_forbidden ends the packet capture, so it
# comes after every test that reaches the stand-in. Restart is last, since it ends the app.
tests="a_dictation_reaches_history home_opens_once a_setting_reaches_the_config a_typed_question_reaches_chat"
tests="$tests mail_tool_off_shows_its_line the_day_answer_says_mail_is_not_updating mail_tool_ask_before_shows_its_line"
tests="$tests thread_read_off_shows_its_line calendar_tool_off_shows_its_line the_google_stand_in_saw_nothing_forbidden"
tests="$tests restart_quits_a_test_copy"
# The scenario's Google account (rig/google.rs) and the day answer's line when mail is not
# updating (pill.rs, MAIL_OFF).
account="google:rig"
mail_off="Mail is not updating: check its tools in Settings"
# A day question (the config's [commands.day]), typed after the name.
day_question="Hyper, what is on today?"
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

# --- Spec 975: the stand-in Google connector ---------------------------------------------------

# The stand-in's record (rig/google.rs, RECORD): one JSON line per request, a `start` line at
# each start after the first.
record() { cat "${data_dir:-$work/data}/google-calls.jsonl" 2> /dev/null; }
record_count() { record | grep -c .; }
# calls_since <n> <tool>: how many calls of <tool> the record holds after its first <n> lines.
calls_since() {
  record | tail -n +"$(($1 + 1))" | jq -c --arg t "$2" 'select(.rpc == "tools/call" and .tool == $t)' 2> /dev/null | grep -c .
}
# A forbidden tool or a token the stand-in does not know was asked for (R-4, R-5).
forbidden_lines() { record | jq -c 'select(.forbidden == true)' 2> /dev/null; }
# review <server>: Review on the rig account's <server>, as the account page's button does
# (`connectors_review`); runs its pulls now. Prints the command's answer.
review() {
  invoke "review_$1" connectors_review "{\"account\":\"$account\",\"server\":\"$1\"}"
  answer "review_$1"
}
tool_select() { [ "$(js home "return !!document.querySelector('select[aria-label=\"$1\"]')")" = true ]; }
tool_is() { [ "$(js home "return (document.querySelector('select[aria-label=\"$1\"]') || {}).value || null")" = "\"$2\"" ]; }
# open_account: Settings → Connectors → the rig account, its Tools shown.
open_account() {
  open_home home
  js home "window.openSettings('connectors/$account'); return true" > /dev/null
  until_n 10 tool_select search_threads
}
# set_tool <tool> <read|ask|off>: through the tool's own <select>, as a person's change does.
set_tool() {
  js home "const s = document.querySelector('select[aria-label=\"$1\"]'); s.value = '$2';
    s.dispatchEvent(new Event('change', {bubbles: true})); return s.value" > /dev/null
  until_n 10 tool_is "$1" "$2"
}
# line_gone <line> <tool>: the page is read (its tool's select is there) and shows no <line>, so
# a page that cannot be read never passes for one without the line (review of PR 998).
line_gone() { tool_select "$2" && ! page_has home "$1"; }

# switched <test> <tool> <access> <line> [while]: sets <tool> to <access> on the account page;
# the page must show <line> and "Set it to Read under Tools."; then runs <while>, a check of its
# own, which prints why it failed; then sets the tool back to Read, and the line must go. Every
# test also asserts the record holds no forbidden line.
switched() {
  local t=$1 tool=$2 access=$3 line=$4 check=${5:-} why=""
  if ! open_account; then
    not_ok "$t" "the account page showed no Tools: $(js home 'return location.hash + " " + document.body.innerText.slice(0, 300)')"
    gone_home
    return
  fi
  if ! set_tool "$tool" "$access"; then
    why="the select of $tool did not take $access"
  elif ! until_n 10 page_has home "$line"; then
    why="no \"$line\" with $tool set to $access: $(js home 'return document.body.innerText.slice(0, 400)')"
  elif ! page_has home "Set it to Read under Tools."; then
    why="no \"Set it to Read under Tools.\" under the line"
  elif [ -n "$check" ]; then
    why=$("$check")
  fi
  # Back to Read whatever happened, so the next test starts from the shipped switches.
  if ! set_tool "$tool" read; then
    [ -n "$why" ] || why="the select of $tool did not go back to read"
  elif [ -z "$why" ] && ! until_n 10 line_gone "$line" "$tool"; then
    why="\"$line\" still shows with $tool back to Read"
  fi
  if [ -z "$why" ] && [ -n "$(forbidden_lines)" ]; then
    why="the stand-in recorded a forbidden call: $(forbidden_lines | head -1)"
  fi
  if [ -z "$why" ]; then ok "$t"; else not_ok "$t" "$why"; fi
  gone_home
}

# reviewed <off server> <on server> <off tool> <on tool>: Review on both servers (the preset's ids,
# gmail and calendar); both must answer, and the record must show the review's <on tool> (so the
# reviews ran) and no <off tool>.
reviewed() {
  local mark on off after first second
  mark=$(record_count)
  first=$(review "$1")
  second=$(review "$2")
  on=$(calls_since "$mark" "$4")
  off=$(calls_since "$mark" "$3")
  # Each Review must have answered, or one that failed before calling anything would pass for
  # one that left the switched tool alone (the first run's "mail" was no server).
  if ! echo "$first" | jq -e 'has("ok")' > /dev/null 2>&1 || ! echo "$second" | jq -e 'has("ok")' > /dev/null 2>&1; then
    echo "a Review did not answer: $1 said $first; $2 said $second"
  elif [ "$on" -lt 1 ]; then
    after=$(record | tail -n "+$((mark + 1))" | jq -c '[.path, .tool]' 2> /dev/null | tr '\n' ' ')
    echo "the reviews made no $4 call, so they did not run (record since: $after)"
  elif [ "$off" -ne 0 ]; then
    echo "the reviews called $3 $off times while it was not Read"
  fi
}
mail_reviewed_without_search() { reviewed gmail calendar search_threads list_events; }
calendar_reviewed_without_events() { reviewed calendar gmail list_events search_threads; }

# AC-18, M-2: search_threads Off.
mail_tool_off_shows_its_line() {
  switched mail_tool_off_shows_its_line search_threads off \
    "Mail is not updating: search_threads is Off." mail_reviewed_without_search
}

# AC-19, M-3 (#953): with search_threads Off, the day answer says mail is not updating.
day_says_mail_off() {
  local asked
  invoke day sheet_ask "{\"thread\":null,\"text\":$(jq -n --arg t "$day_question" '$t')}"
  asked=$(answer day)
  if [ "$(echo "$asked" | jq -r '.ok.kind // empty' 2> /dev/null)" != card ]; then
    echo "the box answered: $asked, not the day card"
  elif ! until_n 10 page_has pill "$mail_off"; then
    echo "the day card does not say \"$mail_off\": $(js pill 'return document.body.innerText.slice(0, 400)')"
  fi
}
the_day_answer_says_mail_is_not_updating() {
  switched the_day_answer_says_mail_is_not_updating search_threads off \
    "Mail is not updating: search_threads is Off." day_says_mail_off
}

# AC-20, M-4: search_threads set to Ask before.
mail_tool_ask_before_shows_its_line() {
  switched mail_tool_ask_before_shows_its_line search_threads ask \
    "Mail is not updating: search_threads is set to Ask before."
}

# AC-21, M-5: get_thread Off.
thread_read_off_shows_its_line() {
  switched thread_read_off_shows_its_line get_thread off \
    "On a busy inbox, archived mail may stay in HyperMe: get_thread is Off."
}

# AC-22, M-6: list_events Off.
calendar_tool_off_shows_its_line() {
  switched calendar_tool_off_shows_its_line list_events off \
    "Calendar is not updating: list_events is Off." calendar_reviewed_without_events
}

# AC-32: the packet capture, as scripts/rig-app-start.sh runs it: every interface, with the
# process of each packet. tcpdump writes its own pid first, since sudo does not pass on a signal
# from this script's process group. Started by scripts/rig-e2e.sh before the app.
capture_pid=""
capture_job=""
capture_start() {
  # Every interface but loopback, where the app talks to its stand-ins and the driver all run
  # long (the first run's capture held none of this script's own request among that traffic).
  # pktap takes at most 8 interfaces: those that are up, or all of them (loopback then left out
  # by text, off_loopback) when there are more.
  local ifs
  ifs=$(ifconfig -lu | tr ' ' '\n' | grep -vx lo0 | paste -sd, -)
  if [ -z "$ifs" ] || [ "$(echo "$ifs" | tr ',' '\n' | grep -c .)" -gt 8 ]; then ifs=all; fi
  say "#   capturing on pktap,$ifs"
  # shellcheck disable=SC2024,SC2016
  sudo -n sh -c 'echo $$ > "$1"; exec tcpdump -i "pktap,$2" -k -n -l -U' capture "$work/tcpdump.pid" "$ifs" \
    > "$work/packets.txt" 2> "$work/tcpdump.err" &
  capture_job=$!
  sleep 3
  capture_pid=$(cat "$work/tcpdump.pid" 2> /dev/null || true)
  if [ -z "$capture_pid" ] || ! kill -0 "$capture_job" 2> /dev/null; then
    capture_pid=""
    say "#   tcpdump did not start: $(tr '\n' ' ' < "$work/tcpdump.err" 2> /dev/null)"
  fi
}
capture_stop() {
  [ -n "$capture_pid" ] || return 0
  sudo -n kill -INT "$capture_pid" 2> /dev/null || true
  for _ in $(seq 1 100); do
    kill -0 "$capture_job" 2> /dev/null || break
    sleep 0.1
  done
  kill -0 "$capture_job" 2> /dev/null && sudo -n kill -KILL "$capture_pid" 2> /dev/null
  capture_pid=""
}
# A packet line names its interface first, then its process and the one it acts for: "(en0,
# proc curl:15922, eproc ...". The app talks to its own stand-ins and the driver on loopback, so
# lo0's lines are not counted; anything else of the app's, by pid or by name, is.
off_loopback() { grep -v '^[^(]*(lo0,' "$work/packets.txt" 2> /dev/null; }
app_packets() { off_loopback | grep -E "proc [^,:]*:$1[,:)]|proc hyperme:"; }
# The capture saw this script's own request to the internet, so an empty one cannot pass.
# Counted, not `grep -q`: under rig-e2e.sh's pipefail an early exit of grep -q fails the pipe
# with the first grep's SIGPIPE on a large capture (the third hosted run).
capture_saw_curl() { [ "$(off_loopback | grep -c 'proc curl:')" -gt 0 ]; }

# AC-32: no sign of a real account. The record holds calls and no forbidden line; the real
# Keychain was not called; and the capture, which saw this script's own request to the internet,
# saw no packet of the app beyond loopback. Ends the capture.
the_google_stand_in_saw_nothing_forbidden() {
  local port calls app_pid=$pid
  port=$(sed -n 's|^endpoint = "http://127.0.0.1:\([0-9]*\)/v1"$|\1|p' "$work/data/config.toml" 2> /dev/null)
  calls=$(curl -s --max-time 5 "http://127.0.0.1:${port:-1}/rig/keychain-calls" || echo none)
  if [ -n "$capture_pid" ]; then
    curl -s -o /dev/null --max-time 10 https://github.com || true
    sleep 2
    capture_stop
    capture_ran=yes
  fi
  if [ "$(record | jq -c 'select(.rpc == "tools/call")' 2> /dev/null | grep -c .)" -lt 1 ]; then
    not_ok the_google_stand_in_saw_nothing_forbidden "the stand-in's record holds no tool call, so it cannot vouch for anything"
  elif [ -n "$(forbidden_lines)" ]; then
    not_ok the_google_stand_in_saw_nothing_forbidden "a forbidden line in the record: $(forbidden_lines | head -1)"
  elif [ "$calls" != 0 ]; then
    not_ok the_google_stand_in_saw_nothing_forbidden "the real Keychain was called (the rig counted: $calls)"
  elif [ "${capture_ran:-}" != yes ]; then
    not_ok the_google_stand_in_saw_nothing_forbidden "no packet capture ran"
  elif ! capture_saw_curl; then
    not_ok the_google_stand_in_saw_nothing_forbidden "the capture did not see this script's own request: it cannot vouch for the app's ($(grep -c . "$work/packets.txt" 2> /dev/null) lines, $(grep -c curl "$work/packets.txt" 2> /dev/null) with curl; tcpdump: $(tail -3 "$work/tcpdump.err" 2> /dev/null | tr '\n' ' '); first: $(head -1 "$work/packets.txt" 2> /dev/null | cut -c1-160))"
  elif [ -n "$(app_packets "$app_pid")" ]; then
    not_ok the_google_stand_in_saw_nothing_forbidden "$(app_packets "$app_pid" | grep -c .) packets of the app beyond loopback, first: $(app_packets "$app_pid" | head -1)"
  else
    ok the_google_stand_in_saw_nothing_forbidden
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
