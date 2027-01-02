#!/bin/bash
# shellcheck disable=SC2034,SC2329 # variables and stand-ins read by the sourced file
# Spec 671 AC-28: the end-to-end run's decision logic, offline, with stand-ins for the driver
# and the app (verifier of PR 934). scripts/rig-e2e-lib.sh is sourced as scripts/rig-e2e.sh
# sources it, nothing is started, and every wait's step is 0:
#   - a wait that never succeeds fails;
#   - each test, against an app that shows nothing, prints `not ok` and never `ok`;
#   - a test prints `ok` when what it reads is there, and not when only half of it is;
#   - M-9's store check reads the question and title without the name;
#   - a run that did not report each listed test exactly once is red, and a run with none too;
#   - spec 1049: the native panel's tabs read from the reader's lines, and a test on
#     rig/awaiting-checks.txt is green only while it reports not ok exactly once;
#   - issue 1496: the run's two halves hold every test once, and each is judged by its own.
#
#   bash scripts/test-rig-e2e.sh
set -u
# Nothing here reaches this Mac's windows, clipboard, keys or other apps.
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/offline-guard.sh"

root=$(cd "$(dirname "$0")/.." && pwd -P)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch" "$offline_dir"' EXIT
total_failures=0
pass() { echo "ok $1"; }
fail() {
  echo "not ok $1"
  total_failures=$((total_failures + 1))
}

# setup <name>: a fresh run's variables and the library, with a driver whose app shows nothing.
setup() {
  work="$scratch/$1"
  mkdir -p "$work/data/history"
  tap="$work/e2e.tap"
  : > "$tap"
  base="http://127.0.0.1:1"
  session=stand-in
  pid=""
  binary="$scratch/none"
  baseline=1
  cleaned="Remind me to water the plants on Friday."
  question="Hyper, what is a leap year?"
  RIG_E2E_TICK=0
  # shellcheck source=scripts/rig-e2e-lib.sh
  . "$root/scripts/rig-e2e-lib.sh"
  wd() { echo '{"value":null}'; }
  js() { echo null; }
  sleep() { :; }
}

if (setup until && ! until_n 2 false && until_n 2 true); then
  pass "a wait that never succeeds fails, one that does succeeds"
else
  fail "a wait that never succeeds fails, one that does succeeds"
fi

# shellcheck disable=SC2154 # tests and failures are set by the sourced library
for t in $(setup list > /dev/null && echo "$tests $reopen_tests"); do
  out=$(
    setup "$t" > /dev/null
    "$t" > /dev/null 2>&1
    cat "$tap"
  )
  if [ "$(echo "$out" | grep -c "^not ok $t\$")" = 1 ] && ! echo "$out" | grep -q "^ok $t\$"; then
    pass "$t prints not ok when the app shows nothing"
  else
    fail "$t prints not ok when the app shows nothing (it printed: $(echo "$out" | tr '\n' ' '))"
  fi
done

out=$(
  setup shown > /dev/null
  in_history_db() { true; }
  on_history() { true; }
  home_is_open() { true; }
  gone_home() { :; }
  a_dictation_reaches_history > /dev/null 2>&1
  printf 'retention_days = "unlimited"\n' > "$work/data/config.toml"
  a_setting_reaches_the_config > /dev/null 2>&1
  cat "$tap"
)
if [ "$(echo "$out" | grep -cE '^ok (a_dictation_reaches_history|a_setting_reaches_the_config)$')" = 2 ]; then
  pass "a test prints ok when what it reads is there"
else
  fail "a test prints ok when what it reads is there (it printed: $(echo "$out" | tr '\n' ' '))"
fi

# #1301: the report must hold the system's own answers, and no other tool may have run. The other
# tools are run once here, so a stand-in that could not note its name would be seen.
tools=$(
  setup tools > /dev/null
  other_tools "$work/other" "$work/names"
  good=$(jq -cn --arg t "macOS 26.7 $(date +%Y)-01-02" '{ok: {text: $t}}')
  [ -z "$(tools_verdict "$good" 26.7 "$work/names")" ] && printf y
  [ -z "$(tools_verdict '{"ok":{"text":"macOS  "}}' 26.7 "$work/names")" ] || printf n
  "$work/other/sw_vers"
  case "$(tools_verdict "$good" 26.7 "$work/names")" in (*"other tools ran: sw_vers"*) printf s ;; esac
  # shellcheck disable=SC2016 # the script's own $0
  [ "$(reopen_script)" = '/bin/sleep 1; /usr/bin/open -n "$0"' ] && printf r
)
if [ "$tools" = ynsr ]; then
  pass "a tool that is not the system's is seen, and the reopen script is read"
else
  fail "a tool that is not the system's is seen, and the reopen script is read (got $tools, expected ynsr)"
fi

# #1318: a link, a folder, a saved report and a copy that opens itself again: `ok` only when the
# thing arrived, and `not ok` with each part of it broken. reached <test> <stand-ins to change>.
# shellcheck disable=SC2032,SC2086 # `kill` is a stand-in here; one word per pid
reached() {
  (
    setup "reached-$RANDOM" > /dev/null
    HOME="$work/home"
    mkdir -p "$HOME/Downloads" "$work/panel" "$work/logs" "$work/data/history/audio"
    command sleep 60 &
    pid=$!
    printf '[providers.rig-speech]\n' > "$work/data/config.toml"
    default_browser() { echo Browser; }
    listen() { :; }
    invoke() {
      case "$2" in
        provider_key_page) grep -q '^key_url = "https://127.0.0.1:4' "$work/data/config.toml" && opened=1 && echo hello > "$work/link.bin" ;;
        samples_reveal) opened=1 ;;
        report_save) panel=1 ;;
      esac
    }
    opened="" panel="" typed=""
    rw() {
      [ -z "$opened" ] || printf '1\t0\tBrowser\t0\t1\t0\t0\t9\t9\tStart\n2\t0\tFinder\t0\t1\t0\t0\t9\t9\tsamples\n'
      [ -z "$panel" ] || printf '3\t0\tosascript\t0\t1\t5\t6\t370\t232\t\n'
    }
    save_panel_pid() { [ -z "$panel" ] || echo 0; }
    real_gesture() {
      if [ "$1" = type ]; then typed=$2; fi
      if [ "$1 $2" = "key return" ]; then
        panel=""
        printf 'a report saved by the rig' > "$HOME/Downloads/$typed"
      fi
    }
    answer() { if [ "$1" = kept ]; then jq -cn --arg p "$HOME/Downloads/$typed" '{ok: $p}'; else echo '{"ok":null}'; fi; }
    kill() { if [ "$1" = 0 ]; then :; else command kill "$@"; fi; }
    # The installed app: `ends` stops the old process, `opens` starts the next one.
    data_dir="$work/data"
    start_installed() { :; }
    restart_offered() { true; }
    next=""
    scenario() { printf "[providers.rig-speech]\n" > "$data_dir/config.toml"; }
    ran() { echo "$1 $2" >> "$work/logs/runs.txt"; }
    ran start "$pid"
    ends() { ran exit "$pid"; command kill "$pid"; wait "$pid" 2> /dev/null; }
    opens() { command sleep 60 & next=$!; ran start "$next"; scenario; }
    # A dictation in progress, number 7, and what the store says of it after the restart.
    allow_installed() { :; }
    rig_post() { echo '{"sent":"press"}'; }
    echo sound > "$work/data/history/audio/7.wav"
    kept=1
    sql() {
      case "$1" in
        *max*) echo 7 ;;
        *"id = 7"*) echo "$kept" ;;
        *) echo 1 ;;
      esac
    }
    installed_pids() { echo "$pid"; [ -z "$next" ] || echo "$next"; }
    installed_version() { echo 99.0.0; }
    press_relaunch() { ends; opens; }
    press_restart() { ends; opens; }
    menu_line() { case "$1" in Install*) ends; opens ;; esac; }
    eval "$2"
    "$1" > /dev/null 2>&1
    command kill "$pid" $next 2> /dev/null
    grep -cE "^ok $1\$" "$tap"
  ) 2> /dev/null
}
reads() { # <1 ok, 0 not ok> <what> <test> <stand-ins to change>
  local got
  got=$(reached "$3" "$4")
  if [ "$got" = "$1" ]; then pass "#1318: $2"; else fail "#1318: $2 (ok lines: $got, expected $1)"; fi
}
link=a_link_opens_in_the_browser folder=show_in_finder_opens_the_folder
report=a_saved_report_is_where_the_panel_says relaunch=relaunch_opens_hyperme_again
setting=a_settings_restart_opens_hyperme_again update=the_install_button_updates_and_opens_hyperme_again
# Each stand-in is run inside `reached`.
# shellcheck disable=SC2016
{
for t in $link $folder $report $relaunch $setting $update; do reads 1 "$t is ok when it arrives" "$t" :; done
reads 0 "a link that starts nothing is red" $link 'invoke() { :; }'
reads 0 "a browser that opens without the link's address is red" $link 'invoke() { opened=1; }'
reads 0 "an address asked for with no browser on screen is red" $link 'default_browser() { echo Other; }'
reads 0 "a folder that does not open is red" $folder 'invoke() { :; }'
reads 0 "a samples window from before proves nothing" $folder 'opened=1'
reads 0 "no save panel is red" $report 'invoke() { :; }'
reads 0 "a report saved nowhere is red" $report 'real_gesture() { [ "$1" != type ] || typed=$2; [ "$1 $2" != "key return" ] || panel=""; }'
reads 0 "a report cut short is red" $report 'real_gesture() { [ "$1" != type ] || typed=$2; [ "$1 $2" != "key return" ] || { panel=""; printf a > "$HOME/Downloads/$typed"; }; }'
reads 1 "a report whose name kept its .txt is ok" $report 'real_gesture() { [ "$1" != type ] || typed="$2.txt"; [ "$1 $2" != "key return" ] || { panel=""; printf "a report saved by the rig" > "$HOME/Downloads/$typed"; }; }'
reads 0 "a report the app places elsewhere is red" $report 'answer() { echo "{\"ok\":\"/elsewhere.txt\"}"; }'
for t in $relaunch $setting $update; do
  reads 0 "$t: nothing opens it again" "$t" 'opens() { :; }'
  reads 0 "$t: it never ended" "$t" 'ends() { :; }'
  reads 0 "$t: two copies opened" "$t" 'installed_pids() { echo "$pid"; [ -z "$next" ] || { echo "$next"; echo 1; }; }'
  reads 0 "$t: the copy that opened is outside the scenario" "$t" 'scenario() { :; }'
  reads 0 "$t: the copy that opened ended at once" "$t" 'opens() { command sleep 60 & next=$!; scenario; }; sleep() { [ "$1" != 5 ] || { command kill "$next"; wait "$next"; }; }'
done
# The old copy ends 0.3 s after the next one began, or wrote a default config first. `sleep` and `kill`
# by their paths: bash 3.2 runs neither through `command` in a group in the background.
slow='sleep() { [ "$1" != 0.1 ] || /bin/sleep 0.1; }'
reads 1 "the next copy's config stays while the old one still ends" $relaunch "$slow"'
  press_relaunch() { ran exit "$pid"; opens; { /bin/sleep 0.3; /bin/kill "$pid"; } & }'
reads 1 "a default config the old copy writes as it ends is gone before the next copy starts" $relaunch "$slow"'
  installed_pids() { echo "$pid"; cat "$work/next" 2> /dev/null; }
  press_relaunch() {
    echo "[speech]" > "$data_dir/config.toml"
    ran exit "$pid"
    { /bin/sleep 0.3; [ -e "$data_dir/config.toml" ] || { /bin/sleep 20 & ran start $!; echo $! > "$work/next"; scenario; }; /bin/kill "$pid"; } &
  }'
reads 0 "a restart into the old version is no update" $update 'installed_version() { echo 0.3.4; }'
# Spec 1049 AC-16: the way back. A start takes the panel its variables ask for, and a click on
# Hyper shows it or takes it away.
back=the_old_panel_opens_on_the_installed_app
panels='RIG_READER=reader; session_env=(A=1); has=""; on=""; driver_up() { :; }
  start_installed() { case "${session_env[*]}" in *HYPERME_NATIVE_PANEL=0*) has=web ;; *) has=native ;; esac; }
  rig_post() { if [ -n "$on" ]; then on=""; else on=$has; fi; }
  panel_read() { [ "$on" = native ] || [ "$on" = both ]; }
  sheet_drawn() { if [ "$on" = web ] || [ "$on" = both ]; then echo true; else echo false; fi; }'
reads 1 "the switch opens the old panel, also after a relaunch, and without it the native one" $back "$panels"
reads 0 "a switch that does nothing is red" $back "$panels; start_installed() { has=native; }"
reads 0 "the old panel without the switch is red" $back "$panels; start_installed() { has=web; }"
reads 0 "a switch lost at a relaunch is red" $back "$panels; press_relaunch() { ends; opens; has=native; }"
reads 0 "both panels at once are red" $back "$panels; start_installed() { has=both; }"
reads 0 "with the switch, no reader proves nothing" $back "$panels; RIG_READER=''"
# #1465
reads 0 "a restart that skips the old copy's Exit is red" $setting 'ends() { command kill "$pid"; wait "$pid"; }'
reads 0 "a new copy that starts before the old one's Exit is red" $setting 'press_restart() { opens; ends; }'
reads 0 "a second copy that started and ended is red" $setting 'press_restart() { ends; opens; ran start 1; }'
reads 0 "a dictation the restart lost is red" $setting 'kept=0'
reads 0 "a dictation whose sound the restart lost is red" $setting 'press_restart() { rm "$work/data/history/audio/7.wav"; ends; opens; }'
reads 0 "no dictation in progress at Restart is red" $setting 'in_progress() { false; }'

# Spec 1293 AC-8: an update pressed during a meeting, on an app that holds it back until the end.
waits=update_waits_for_a_meeting
held='version=0.3.4; reinstall_old() { :; }; installed_version() { echo "$version"; }; menu_line() { :; }
  menu_says() { true; }; meet_begin() { echo m1; }; meet_recording() { true; }
  invoke() { version=99.0.0; ends; opens; };'
reads 1 "an update that waits for the meeting is ok" $waits "$held"
reads 0 "no meeting proves nothing" $waits "$held meet_begin() { :; }"
reads 0 "an app that is new already proves nothing" $waits "$held version=99.0.0"
reads 0 "a menu that does not say why is red" $waits "$held menu_says() { false; }"
reads 0 "an app replaced during the meeting is red" $waits "$held"' menu_line() { case "$1" in Install*) version=99.0.0 ;; esac; }'
reads 0 "a restart during the meeting is red" $waits "$held"' menu_line() { case "$1" in Install*) ends; opens ;; esac; }'
reads 0 "a recording that stopped is red" $waits "$held"' menu_line() { case "$1" in Install*) meet_recording() { false; } ;; esac; }'
reads 0 "an update that never goes on is red" $waits "$held invoke() { :; }"
reads 0 "a restart after the meeting into the old version is red" $waits "$held invoke() { ends; opens; }"
}

# A test that reads two things fails when only one of them is there.
half() { # <check that holds> -> the history test's line
  (
    setup "half-$1" > /dev/null
    eval "$1() { true; }"
    home_is_open() { true; }
    gone_home() { :; }
    a_dictation_reaches_history > /dev/null 2>&1
    grep -E '^(not )?ok a_dictation_reaches_history$' "$tap"
  )
}
if [ "$(half in_history_db)" = "not ok a_dictation_reaches_history" ] \
  && [ "$(half on_history)" = "not ok a_dictation_reaches_history" ]; then
  pass "a_dictation_reaches_history needs both the store and the History page"
else
  fail "a_dictation_reaches_history needs both the store and the History page (store only: $(half in_history_db); page only: $(half on_history))"
fi

# #1224 AC-7: the microphone's kind passes as one of its five words, beside the first sample's age
# and nothing else; a name in its place, a field too many, `unknown`, no kind, no span, or a good
# span beside a bad one is red.
if command -v sqlite3 > /dev/null; then
  good='{"first_sample_ago_us":21000,"input":"virtual"}'
  named='{"first_sample_ago_us":21000,"input":"Desk microphone"}'
  kinds=$(
    for spans in "('mic_start', '$good')" \
      "('mic_start', '$named')" \
      "('mic_start', '{\"first_sample_ago_us\":21000,\"input\":\"usb\",\"name\":\"Desk microphone\"}')" \
      "('mic_start', '{\"first_sample_ago_us\":21000,\"input\":\"unknown\"}')" \
      "('mic_start', '{\"first_sample_ago_us\":21000}')" \
      "('capture', '{}')" \
      "('mic_start', '$good'), ('mic_start', '$named')"; do
      (
        setup mic-kind > /dev/null
        rm -f "$work/data/history/history.sqlite3"
        sqlite3 "$work/data/history/history.sqlite3" "CREATE TABLE span (name TEXT, fields TEXT);
          INSERT INTO span VALUES $spans;"
        if microphone_traced; then printf y; else printf n; fi
      )
    done
  )
  if [ "$kinds" = ynnnnnn ]; then
    pass "the microphone's kind is one of five words, never a name"
  else
    fail "the microphone's kind is one of five words, never a name (got $kinds, expected ynnnnnn)"
  fi
fi

# #1224 AC-10: a wait of 0 or more passes; none, a word, one over 5 s, no dictation, or a good one
# beside a dictation with none is red.
if command -v sqlite3 > /dev/null; then
  waits=$(
    for spans in "('dictation', '{\"press_wait_us\":0}')" \
      "('dictation', '{\"press_wait_us\":1700}')" \
      "('dictation', '{}')" \
      "('dictation', '{\"press_wait_us\":\"1700\"}')" \
      "('dictation', '{\"press_wait_us\":5000001}')" \
      "('capture', '{\"press_wait_us\":1700}')" \
      "('dictation', '{\"press_wait_us\":1700}'), ('dictation', '{}')"; do
      (
        setup press-wait > /dev/null
        rm -f "$work/data/history/history.sqlite3"
        sqlite3 "$work/data/history/history.sqlite3" "CREATE TABLE span (name TEXT, fields TEXT);
          INSERT INTO span VALUES $spans;"
        if press_traced; then printf y; else printf n; fi
      )
    done
  )
  if [ "$waits" = yynnnnn ]; then
    pass "every dictation says how long its press waited"
  else
    fail "every dictation says how long its press waited (got $waits, expected yynnnnn)"
  fi
fi

# Spec 12 AC-57: the two learning checks, on what the stand-in received and what waits.
if command -v sqlite3 > /dev/null; then
  learning() { # test, what /rig/said answers, the facts that wait -> its line
    (
      setup "learning-$1" > /dev/null
      data_dir="$work/data" reply="Thanks." heard=$2
      rm -f "$data_dir/knowledge.sqlite3"
      sqlite3 "$data_dir/knowledge.sqlite3" "CREATE TABLE fact (change TEXT, body TEXT); $3"
      learn_question() { :; }
      launch() { :; }
      stop() { :; }
      clear_pill() { :; }
      keep_keychain() { :; }
      rig_get() { echo "$heard"; }
      "$1" > /dev/null 2>&1
      grep -Eo '^(not )?ok' "$tap"
    )
  }
  asks() { jq -cn --arg s "$1" '{"1": {"rig-learning": ["save_facts " + $s], "rig-chat": ["Thanks."]}}'; }
  one="INSERT INTO fact VALUES (NULL, 'leads the design team');"
  verdicts=$(
    learning learning_is_off '{"1":{"rig-chat":["runs the night shift"]}}' ""
    learning learning_is_off "$(asks "runs the night shift")" ""
    learning learning_is_off "" ""
    learning learn_from_a_question "$(asks "leads the design team")" "$one"
    learning learn_from_a_question '{"1":{}}' "$one"
    learning learn_from_a_question "$(asks "leads the design team")" ""
    learning learn_from_a_question "$(asks "leads the design team")" "INSERT INTO fact VALUES ('c1', 'leads the design team');"
    learning learn_from_a_question "$(asks "leads the design team Thanks.")" "$one"
    learning learn_from_a_question "$(asks "leads the design team, runs the night shift")" "$one"
  )
  if [ "$(tr '\n' ',' <<< "$verdicts")" = "ok,not ok,not ok,ok,not ok,not ok,not ok,not ok,not ok," ]; then
    pass "AC-57: learning's checks tell a request too many, an answer sent and a fact that does not wait"
  else
    fail "AC-57: learning's checks tell a request too many, an answer sent and a fact that does not wait ($(tr '\n' ',' <<< "$verdicts"))"
  fi
else
  fail "AC-57: learning's checks (no sqlite3)"
fi

if command -v sqlite3 > /dev/null; then
  verdicts=$(
    setup store > /dev/null
    sqlite3 "$work/data/history/history.sqlite3" "
      CREATE TABLE chat_threads (id INTEGER PRIMARY KEY, title TEXT);
      CREATE TABLE chat_turns (id INTEGER PRIMARY KEY, thread_id INTEGER, question TEXT);
      INSERT INTO chat_threads VALUES (1, NULL), (2, NULL), (3, 'Hyper, what is a leap year?');
      INSERT INTO chat_turns VALUES (1, 1, 'What is a leap year?'), (2, 2, 'Hyper, what is a leap year?'),
        (3, 3, 'what is a leap year?');"
    for thread in 1 2 3; do
      if asked_without_the_name "$thread"; then printf y; else printf n; fi
    done
  )
  # The Chat test itself: the page shows the question and answer, so the store decides.
  chat_with() { # thread -> the Chat test's line
    (
      setup "chat-$1" > /dev/null
      cp "$scratch/store/data/history/history.sqlite3" "$work/data/history/"
      chosen=$1
      answer() { echo "{\"ok\":{\"thread\":$chosen}}"; }
      chat_shows() { true; }
      page_has() { false; }
      home_is_open() { true; }
      gone_home() { :; }
      a_typed_question_reaches_chat > /dev/null 2>&1
      grep -E '^(not )?ok a_typed_question_reaches_chat$' "$tap"
    )
  }
  verdicts="$verdicts $(chat_with 1 | cut -c1-2) $(chat_with 2 | cut -c1-2)"
  if [ "$verdicts" = "ynn ok no" ]; then
    pass "M-9's store check reads the question and the title without the name, and the Chat test uses it"
  else
    fail "M-9's store check reads the question and the title without the name (threads 1 to 3, then the Chat test on 1 and 2: $verdicts, not "ynn ok no")"
  fi
else
  fail "M-9's store check reads the question and the title without the name (no sqlite3)"
fi

# #1027: the typed task test passes only when the store holds the title with its capital and
# Today shows it so; a store with only the lower-case title, or a page without it, fails.
if command -v sqlite3 > /dev/null; then
  typed_with() { # <case> <title in the store> <page shows it: true|false> -> the test's line
    (
      setup "typed-$1" > /dev/null
      sqlite3 "$work/data/hyperme.sqlite3" \
        "CREATE TABLE task (id INTEGER PRIMARY KEY, title TEXT); INSERT INTO task VALUES (7, '$2');"
      shown=$3
      answer() { echo '{"ok":null}'; }
      home_is_open() { true; }
      js() { echo "$shown"; }
      gone_home() { :; }
      a_typed_task_starts_with_a_capital > /dev/null 2>&1
      grep -E '^(not )?ok a_typed_task_starts_with_a_capital$' "$tap" | cut -c1-2
    )
  }
  verdicts="$(typed_with 1 "Call the bank" true) $(typed_with 2 "call the bank" true) $(typed_with 3 "Call the bank" false)"
  if [ "$verdicts" = "ok no no" ]; then
    pass "the typed task test needs the capital title in the store and on Today"
  else
    fail "the typed task test needs the capital title in the store and on Today (capital and shown, lower-case, not shown: $verdicts, not \"ok no no\")"
  fi
else
  fail "the typed task test needs the capital title in the store and on Today (no sqlite3)"
fi

# tally_of <lines>: the failures tally adds to a report holding those lines.
tally_of() {
  (
    setup tally > /dev/null
    printf '%s' "$1" > "$tap"
    tally > /dev/null
    echo "$failures"
  )
}
every=$(for t in $(setup list > /dev/null && echo "$tests"); do echo "ok $t"; done)
twice="$every
ok home_opens_once"
one_not_ok=${every/ok a_setting_reaches_the_config/not ok a_setting_reaches_the_config}
missing=$(echo "$every" | grep -v '^ok restart_quits_a_test_copy$')
got="$(tally_of "") $(tally_of "$every") $(tally_of "$twice") $(tally_of "$one_not_ok") $(tally_of "$missing")"
count=$(echo "$every" | grep -c .)
if [ "$got" = "$count 0 1 0 1" ]; then
  pass "a run is red unless each listed test reported exactly once, and red with none"
else
  fail "a run is red unless each listed test reported exactly once, and red with none (none, all, one twice, one not ok, one missing: $got, not $count 0 1 0 1)"
fi

# Spec 1049 AC-7 (its tab part): what the reader's lines say about the native panel's tabs. The
# lines are as rig/probe/Reader.swift prints them (one JSON object a line).
panel_tree() { # <tab:todo value> <count> <row kinds, space-separated>
  printf '{"depth":0,"role":"AXWindow","title":"Quick panel"}\n'
  printf '{"depth":1,"id":"tab:todo","role":"AXRadioButton","title":"To do","value":%s}\n' "$1"
  printf '{"depth":1,"id":"tab:chat","role":"AXRadioButton","title":"Chat","value":0}\n'
  printf '{"depth":1,"id":"tab:dictations","role":"AXRadioButton","title":"Dictations","value":0}\n'
  printf '{"depth":1,"id":"count:todo","role":"AXStaticText","value":"%s"}\n' "$2"
  local i=0 k
  for k in $3; do i=$((i + 1)); printf '{"depth":2,"id":"row:%s:%s","role":"AXRow","label":"row %s"}\n' "$k" "$i" "$i"; done
}
tabs_case() { # <want 0|1> <case> <tree args...>
  local want=$1 name=$2 got=0
  shift 2
  (
    setup tabs > /dev/null
    panel_tree "$@" > "$work/tree.jsonl"
    panel_tabs_verdict "$work/tree.jsonl"
  ) > "$scratch/tabs.out" 2>&1 || got=1
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (said: $(tr '\n' ' ' < "$scratch/tabs.out"))"; fi
}
tabs_case 0 "AC-7: three tabs, To do shown, count 4 and the seeded rows in order read as the seed" 1 4 "event waiting task task mail"
tabs_case 1 "AC-7: To do's rows in another order are red" 1 4 "event task waiting task mail"
tabs_case 1 "AC-7: a count that is not 4 is red" 1 5 "event waiting task task mail"
tabs_case 1 "AC-7: To do not the tab shown is red" 0 4 "event waiting task task mail"
order_case() { # <want 0|1> <case> <task ids in the tree's order>
  local want=$1 name=$2 got=0 k
  (
    setup tabs > /dev/null
    for k in $3; do printf '{"depth":2,"id":"row:task:%s","role":"AXRow"}\n' "$k"; done > "$work/tree.jsonl"
    panel_task_order_verdict "$work/tree.jsonl" 5 9
  ) > "$scratch/tabs.out" 2>&1 || got=1
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (said: $(tr '\n' ' ' < "$scratch/tabs.out"))"; fi
}
order_case 0 "AC-7 (5.7): the overdue task's row, then the GitHub task's" "5 9"
order_case 1 "AC-7 (5.7): the GitHub task before the overdue task is red" "9 5"
order_case 1 "AC-7 (5.7): a task row missing is red" "5"
age_case() { # <want 0|1> <case> <age line> <minutes since the newest message>
  local want=$1 name=$2 got=0
  (
    setup tabs > /dev/null
    {
      printf '{"depth":2,"id":"row:task:1","role":"AXGroup","title":"Renew the passport"}\n'
      printf '{"depth":3,"id":null,"role":"AXStaticText","value":"overdue"}\n'
      printf '{"depth":2,"id":"row:mail:2","role":"AXGroup","title":"Sam Rivera · Lunch"}\n'
      printf '{"depth":3,"id":null,"role":"AXStaticText","value":"Sam Rivera · Lunch"}\n'
      [ -z "$3" ] || printf '{"depth":3,"id":null,"role":"AXStaticText","value":"%s"}\n' "$3"
      printf '{"depth":2,"id":"click-to-choose","role":"AXStaticText","value":"Click to choose"}\n'
    } > "$work/tree.jsonl"
    panel_mail_age_verdict "$work/tree.jsonl" "$4"
  ) > "$scratch/tabs.out" 2>&1 || got=1
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (said: $(tr '\n' ' ' < "$scratch/tabs.out"))"; fi
}
age_case 0 "AC-7: a mail row that says now, a minute after its message" "now" 1
age_case 0 "AC-7: a mail row that says 12 min, 12 minutes after" "12 min" 12
age_case 0 "AC-7: a mail row that says 2 h, 150 minutes after" "2 h" 150
age_case 0 "AC-7: a mail row that says yesterday, 20 hours after" "yesterday" 1200
age_case 1 "AC-7: 'now' for a message 20 hours old is red (a clock read wrong)" "now" 1200
age_case 1 "AC-7: '12 min' for a message 40 minutes old is red" "12 min" 40
age_case 1 "AC-7: '2 h' for a message 20 hours old is red" "2 h" 1200
age_case 1 "AC-7: a date (1 Jan) is red" "1 Jan" 1200
age_case 1 "AC-7: a mail row with no age is red (Click to choose is not its age)" "" 1200
age_case 1 "AC-7: no time for the thread in the store is red" "now" ""
minute_case() { # <want 0|1> <case> <reads json>
  local want=$1 name=$2 got=0
  (setup tabs > /dev/null && panel_minute_read_verdict "$3" 1800000060000) > "$scratch/tabs.out" 2>&1 || got=1
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (said: $(tr '\n' ' ' < "$scratch/tabs.out"))"; fi
}
minute_case 0 "AC-7: a read that began 5 ms after the minute" "[1800000010000,1800000060005]"
minute_case 1 "AC-7: no read after the opening's is red" "[1800000010000]"
minute_case 1 "AC-7: a read just before the minute is red" "[1800000010000,1800000059995]"
minute_case 1 "AC-7: a read 5 s after the minute is red" "[1800000010000,1800000065000]"
minute_case 1 "AC-7: no reads at all (null) is red" "null"
turn_case() { # <want 0|1> <case> <before> <after> <reads>
  local want=$1 name=$2 got=0
  (setup tabs > /dev/null && panel_date_turn_verdict "$3" "$4" "$5" 1800000060000 "Saturday 19 December" "Sunday 20 December") \
    > "$scratch/tabs.out" 2>&1 || got=1
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (said: $(tr '\n' ' ' < "$scratch/tabs.out"))"; fi
}
turn_case 0 "AC-7: the header turns at the day's turn, read again 5 ms after it" "Saturday 19 December" "Sunday 20 December" "[1800000010000,1800000060005]"
turn_case 1 "AC-7: a header still on the day before after the turn is red" "Saturday 19 December" "Saturday 19 December" "[1800000010000,1800000060005]"
turn_case 1 "AC-7: no read after the turn is red (the date drawn by another read)" "Saturday 19 December" "Sunday 20 December" "[1800000010000]"
turn_case 1 "AC-7: a header already on the new day before the turn is red" "Sunday 20 December" "Sunday 20 December" "[1800000060005]"
turn_case 1 "AC-7: a read 4 s after the turn is red" "Saturday 19 December" "Sunday 20 December" "[1800000064000]"
day=$(setup tabs > /dev/null; TZ=UTC panel_long_day 1797724800)
if [ "$day" = "Sunday 20 December" ]; then pass "AC-7: the header's date for a moment, as long_day writes it"; else fail "AC-7: the header's date for a moment (${day})"; fi
empty_tree() { (setup tabs > /dev/null && : > "$work/tree.jsonl" && panel_tabs_verdict "$work/tree.jsonl") > /dev/null 2>&1; }
if empty_tree; then fail "AC-7: a tree with nothing in it is red"; else pass "AC-7: a tree with nothing in it is red"; fi

# Spec 1049 slice 3 (#1107, live::panel_tab_click): a real click goes to the centre of an
# element's frame in the reader's lines; an element with no frame, or none of that id, gives no
# point; the tab shown is read as the verdict reads it.
point_of() { (setup point > /dev/null && printf '%s\n' "$1" > "$work/tree.jsonl" && panel_point "$work/tree.jsonl" "$2") 2> /dev/null; }
got="$(point_of '{"id":"tab:chat","frame":[100,40,80,28.5]}' tab:chat)|$(point_of '{"id":"tab:chat"}' tab:chat)|$(point_of '{"id":"tab:todo","frame":[1,2,3,4]}' tab:chat)"
shown=$(setup point > /dev/null && panel_tree 0 4 "" > "$work/tree.jsonl" && printf '{"id":"tab:chat","selected":true}\n' >> "$work/tree.jsonl" && panel_shown_tab "$work/tree.jsonl")
if [ "$got" = "140 54||" ] && [ "$shown" = "tab:chat" ]; then
  pass "#1107: a click lands at the centre of the element's frame, and the tab shown is read"
else
  fail "#1107: a click lands at the centre of the element's frame, and the tab shown is read (got '$got', shown '$shown')"
fi

# Spec 1049 AC-8: what the rig recorded, read as the checks read it: the addresses opened (Join's
# meeting link, Reply's Gmail thread with or without the account), the issues the stand-in GitHub
# server closed, and the approvals one account sent back in the stand-in Google connector's record.
recorded() { # <opened JSON> <github JSON> -> joined,reply,closed
  local opened_json=$1 github_json=$2
  (
    setup recorded > /dev/null
    rig_get() { case $1 in /rig/opened) echo "$opened_json" ;; /rig/github) echo "$github_json" ;; esac; }
    joined && printf yes || printf no
    printf ,
    reply_opened thread-t1 && printf yes || printf no
    printf ,
    issue_closed && printf yes || printf no
  )
}
got="$(recorded '["https://meet.example.net/rig-standup","https://mail.google.com/mail/?authuser=rig%40example.org#all/thread-t1"]' '{"closed":["rig-example/demo#7"]}')"
got="$got $(recorded '["https://meet.example.net/rig-standup/x","https://mail.google.com/mail/#all/thread-t10"]' '{"closed":["rig-example/demo#70"]}')"
got="$got $(recorded '' '')"
if [ "$got" = "yes,yes,yes no,no,no no,no,no" ]; then
  pass "AC-8: Join's and Reply's addresses and the GitHub close are read from the rig exactly"
else
  fail "AC-8: Join's and Reply's addresses and the GitHub close are read from the rig exactly (got $got)"
fi
approvals() { # <record lines> -> the count for work, or "none"
  (
    setup approvals > /dev/null
    printf '%b' "$1" > "$work/data/google-calls.jsonl"
    [ -n "$1" ] || rm "$work/data/google-calls.jsonl"
    approvals_sent work || printf none
  )
}
asked='{"rpc":"tools/call","tool":"list_events","account":"work","request_state":null,"choice":null}\n'
answered='{"rpc":"tools/call","tool":"list_events","account":"work","request_state":"standin-state-1","choice":"ALLOW_ONCE"}\n'
other='{"rpc":"tools/call","tool":"create_draft","account":"rig","request_state":"standin-state-2","choice":"ALLOW_ONCE"}\n'
got="$(approvals "$asked$asked$other") $(approvals "$asked$answered") $(approvals '')"
if [ "$got" = "0 1 none" ]; then
  pass "AC-8: an approval sent back by one account is counted from the record, and no record is not 0"
else
  fail "AC-8: an approval sent back by one account is counted from the record, and no record is not 0 (got $got)"
fi

# Spec 1049 AC-10b: what the reader's lines and the window list say about the panel opened by
# the shortcut with Hyper hidden.
hidden_case() { # <want 0|1> <case> <field focused: true|false> <hyper on screen: 1|0>
  local want=$1 name=$2 got=0
  (
    setup hidden > /dev/null
    pid=4242
    printf '{"depth":0,"role":"AXWindow","title":"Quick panel"}\n{"depth":1,"role":"AXTextField","focused":%s}\n' "$3" > "$work/tree.jsonl"
    printf '7\t4242\thyperme\t25\t%s\t700\t800\t96\t96\t\n8\t4242\thyperme\t25\t1\t500\t300\t420\t520\tQuick panel\n' "$4" > "$work/windows.tsv"
    panel_hidden_verdict "$work/tree.jsonl" "$work/windows.tsv"
  ) > "$scratch/hidden.out" 2>&1 || got=1
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (said: $(tr '\n' ' ' < "$scratch/hidden.out"))"; fi
}
hidden_case 0 "AC-10b: the box has the cursor and Hyper is not on screen" true 0
hidden_case 1 "AC-10b: a box without the cursor is red" false 0
hidden_case 1 "AC-10b: Hyper on screen is red" true 1
hidden_case 1 "#1364: a Hyper that came or went as the list was read is red" true "?"
no_list() { (setup hidden > /dev/null && pid=1 && printf '{"role":"AXTextField","focused":true}\n' > "$work/tree.jsonl" && : > "$work/w.tsv" && panel_hidden_verdict "$work/tree.jsonl" "$work/w.tsv") > /dev/null 2>&1; }
if no_list; then fail "AC-10b: no window list is red"; else pass "AC-10b: no window list is red"; fi

# Spec 1049 slice 3: To do's verdicts, each on recorded lines (the reader's, the window list's, the
# rig's answers), green on what the AC says and red on each way it can be wrong.
# verdict_is <want 0|1> <case> <command...>: the command's status is the one wanted. A command that
# does not exist (127) is never the wanted red: it says nothing about the case (#1333).
verdict_is() {
  local want=$1 name=$2 got
  shift 2
  ("$@") > "$scratch/v.out" 2>&1
  got=$?
  case "$got" in 0 | 127) ;; *) got=1 ;; esac
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (said: $(tr '\n' ' ' < "$scratch/v.out"))"; fi
}
said=$(verdict_is 1 missing no_such_command_1333)
if [[ "$said" == "not ok missing"* ]]; then
  pass "a command that does not exist is not the wanted red"
else
  fail "a command that does not exist is not the wanted red"
fi
# on_tree <lines> <verdict> [args...]: the verdict on a tree file holding those lines.
on_tree() {
  local lines=$1
  shift
  setup s3 > /dev/null
  printf '%b' "$lines" > "$work/t.jsonl"
  "$1" "$work/t.jsonl" "${@:2}"
}
verdict_is 0 "AC-7: the ring on before and off after To do showed" bash -c ". '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_ring_verdict true false"
verdict_is 1 "AC-7: a ring that was not on before shows no clearing" bash -c "tap=/dev/null; . '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_ring_verdict false false"
verdict_is 1 "AC-7: a ring still on after To do is red" bash -c "tap=/dev/null; . '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_ring_verdict true true"
verdict_is 1 "AC-7: an unread ring is red" bash -c "tap=/dev/null; . '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_ring_verdict true ''"

row='{"id":"row:task:9","label":"Call the bank"}\n'
verdict_is 0 "#1107: the task added while open shows as its row" on_tree "$row" panel_follows_verdict 9
verdict_is 1 "#1107: no row of that task is red" on_tree '{"id":"row:task:8","label":"Call the bank"}\n' panel_follows_verdict 9
verdict_is 1 "#1107: a row of that id with other words is red" on_tree '{"id":"row:task:9","label":"Water the plants"}\n' panel_follows_verdict 9

verdict_is 0 "AC-7 (5.7): To do's tab event read the task written meanwhile, ring off" on_tree '{"id":"tab:todo","value":1}\n{"id":"row:task:7","label":"Water the plants"}\n' panel_tab_read_verdict 7 false
verdict_is 1 "AC-7 (5.7): no row of that task after To do's tab event is red (tab_shown read nothing)" on_tree '{"id":"tab:todo","value":1}\n{"id":"row:task:6"}\n' panel_tab_read_verdict 7 false
verdict_is 1 "AC-7 (5.7): the ring on after To do's tab event is red" on_tree '{"id":"row:task:7"}\n' panel_tab_read_verdict 7 true
verdict_is 1 "AC-7 (5.7): no task written is red" on_tree '{"id":"row:task:7"}\n' panel_tab_read_verdict '' false

mem() { setup s3 > /dev/null && panel_tab_memory_verdict "$@"; }
verdict_is 0 "R-14 (slice 3): closed on Chat, it reopens on Chat twice" mem tab:chat tab:chat
verdict_is 1 "R-14 (slice 3): reopening on To do after closing on Chat is red (closed_on, last_closed)" mem tab:todo tab:todo
verdict_is 1 "R-14 (slice 3): the second reopening on To do is red (the slot's tab, mac::open)" mem tab:chat tab:todo
verdict_is 1 "R-14 (slice 3): no panel read on reopening is red" mem none none

verdict_is 0 "AC-7 (7.6): Join refused on an http:// link shows its note and opens nothing" on_tree '{"id":"note","value":"Only web links open from Home"}\n' panel_failed_note_verdict ''
verdict_is 1 "AC-7 (7.6): no note after a refused Join is red (mac::failed did nothing)" on_tree '{"id":"row:event:next"}\n' panel_failed_note_verdict ''
verdict_is 1 "AC-7 (7.6): a refused Join that opened the link is red" on_tree '{"id":"note","value":"Only web links open from Home"}\n' panel_failed_note_verdict 'http://meet.example.net/rig-plain'

undo_gone() { setup s3 > /dev/null && panel_undo_gone_verdict "$@"; }
verdict_is 0 "AC-8 (7.6): ⌘Z on a reopened task says so, and a second ⌘Z leaves it done" undo_gone "Only a done task can be undone" "done"
verdict_is 1 "AC-8 (7.6): no note after the failed ⌘Z is red" undo_gone "" "done"
verdict_is 1 "AC-8 (7.6): a second ⌘Z that undid the tick again is red (the entry stayed)" undo_gone "Only a done task can be undone" open

undo_page() { setup s3 > /dev/null && undo_page_verdict "$@"; }
given="2026-11-27 2026-11-27 10:00"
verdict_is 0 "#1345: Undo on the Commands page that leaves no day and no due time is green" undo_page "$given" undone "none none none"
verdict_is 1 "#1345: a due time left after Undo is red" undo_page "$given" undone "$given"
verdict_is 1 "#1345: a day left after Undo is red" undo_page "$given" undone "2026-11-27 none none"
verdict_is 1 "#1345: a command that gave nothing is red (nothing measured)" undo_page "none none none" undone "none none none"
verdict_is 1 "#1345: a command not undone is red" undo_page "$given" "done" "none none none"
verdict_is 1 "#1345: a task not read is red" undo_page "" "" ""

done_card() { setup s3 > /dev/null && done_card_verdict "$@"; }
verdict_is 0 "#1361: a done card there at 7 s, with its line, gone by 15 s, its task kept, is green" done_card yes true yes yes "done" open
verdict_is 1 "#1361: a done card gone before 7 s is red" done_card yes true no yes "done" open
verdict_is 1 "#1361: a done card with no line is red" done_card yes false yes yes "done" open
verdict_is 1 "#1361: a done card that never leaves is red" done_card yes true yes no "" open
verdict_is 1 "#1361: no done card is red (nothing measured)" done_card no "" no no "" ""
after_dictation() { setup s3 > /dev/null && after_dictation_verdict "$@"; }
verdict_is 0 "#1361: a card that starts again after a dictation, Undo working, is green" after_dictation yes yes true undone
verdict_is 1 "#1361: a line that ran on during the dictation is red" after_dictation no yes true undone
verdict_is 1 "#1361: a card gone too soon after the dictation is red" after_dictation yes no "" "done"
verdict_is 1 "#1361: no Undo after the dictation is red" after_dictation yes yes false "done"
verdict_is 1 "#1361: an Undo that undid nothing is red" after_dictation yes yes true "done"
# What the page kept of the line (line_kept): each change once, with its time.
line_was() { setup s3 > /dev/null && line_stopped_and_went_on "$1" "${2-4000}"; }
verdict_is 0 "#1361: a line that stopped and went on is read from the page's own record" line_was '[[100,"runs"],[4100,"stopped"],[6300,"runs"]]'
verdict_is 1 "#1361: a line that never stopped did not stop" line_was '[[100,"runs"],[10100,"gone"]]'
verdict_is 1 "#1361: a line that stopped and did not go on did not go on" line_was '[[100,"runs"],[4100,"stopped"]]'
verdict_is 1 "#1361: a card that left while its line was stopped did not go on" line_was '[[100,"runs"],[4100,"stopped"],[6300,"gone"]]'
verdict_is 1 "#1361: a line that stopped only 6 s after the press is late" line_was '[[100,"runs"],[10000,"stopped"],[12200,"runs"]]'
verdict_is 1 "#1361: a line that stopped before the press did not stop for it" line_was '[[100,"runs"],[3000,"stopped"],[3500,"runs"]]'
verdict_is 1 "#1361: no record is no answer" line_was ""
verdict_is 1 "#1361: no time of the press is no answer" line_was '[[100,"runs"],[4100,"stopped"],[6300,"runs"]]' ""
line_waits() { setup s3 > /dev/null && [ "$(line_wait "$1" "$2")" = "$3" ]; }
verdict_is 0 "#1361: the 6 s count from the line's new start, by the page" line_waits '[[100,"runs"],[4100,"stopped"],[6300,"runs"]]' 8300 4
verdict_is 0 "#1361: 6 s already gone are not waited for again" line_waits '[[100,"runs"],[4100,"stopped"],[6300,"runs"]]' 13000 0
verdict_is 0 "#1361: with no record it waits the whole 6 s" line_waits "" "" 6
undo_late() { setup s3 > /dev/null && undo_late_verdict "$@"; }
verdict_is 0 "#1361: Undo pressed at 7 s that took the task away is green" undo_late true undone dropped
verdict_is 1 "#1361: no Undo at 7 s is red" undo_late false "done" open
verdict_is 1 "#1361: a task still open after Undo is red" undo_late true undone open

yesclick() { setup s3 > /dev/null && panel_yes_click_verdict "$@"; }
verdict_is 0 "AC-8: a click on the offer's Yes that closed the issue once more is green" yesclick 1 2
verdict_is 1 "AC-8: the Yes click sent but no close recorded is red" yesclick 1 1
verdict_is 1 "AC-8: a Yes click that closed the issue twice is red" yesclick 1 3
verdict_is 1 "AC-8: closes not read is red" yesclick "" 1
follows() { setup s3 > /dev/null && home_follows_verdict "$@"; }
verdict_is 0 "spec 92 R-21: Home, left open, shows the task the ask box added" follows false true true
verdict_is 1 "spec 92 R-21: Home not showing it is red (today_changed did nothing)" follows false true false
verdict_is 1 "spec 92 R-21: the task not stored is red" follows false false false
verdict_is 1 "spec 92 R-21: Home showing it before the ask is red (nothing measured)" follows true true true
verdict_is 1 "spec 92 R-21: Home never read before the ask is red" follows none true true
followsays() { [[ "$(setup s3 > /dev/null && home_follows_verdict none true true)" == "Home's Today did not open" ]]; }
verdict_is 0 "spec 92 R-21: Home never read before the ask says Today did not open" followsays

web() { setup s3 > /dev/null && web_sheet_verdict "$@"; }
ok_row="Google Calendar calendar wants your OK before HyperMe reads it for work Review"
verdict_is 0 "R-14, R-17 (web sheet): Waiting lists work's OK and Chat is kept" web "$ok_row" Chat
verdict_is 1 "R-17 (web sheet): Waiting with no row is red (home_waiting gave none)" web "" Chat
verdict_is 1 "R-17 (web sheet): a Waiting row of another account is red" web "Google Calendar calendar wants your OK before HyperMe reads it for rig" Chat
verdict_is 1 "R-14 (web sheet): reopening on Today after closing on Chat is red (sheet_closed kept nothing)" web "$ok_row" Today
verdict_is 1 "R-14 (web sheet): no tab read on reopening is red" web "$ok_row" ""

# Issue 1595, web_sheet_open with the rig stood in: <what each click does, in order> <clicks wanted>.
# `stays`: the sheet shows and stays. `moved`: it shows, then the app closes it because Hyper moved.
# `never`: nothing shows and nothing says why. `bubble`: closed by a click on Hyper, another cause.
# `late`: it shows, then goes with no mark. Another number of clicks is 127, never the wanted red.
web_open_of() {
  setup websheet > /dev/null
  local clicks=0 does=$1 now="" polls=0 rc=0
  : > "$work/perf.log"
  rig_post() {
    clicks=$((clicks + 1))
    now=$(echo "$does" | cut -d ' ' -f "$clicks")
    polls=0
    echo "click 1" >> "$work/perf.log"
  }
  web_sheet_shown() {
    polls=$((polls + 1))
    case $now in
      stays) return 0 ;;
      moved) echo "closed Moved 2" >> "$work/perf.log"; [ "$polls" = 1 ] ;;
      late) [ "$polls" = 1 ] ;;
      bubble) echo "closed Bubble 2" >> "$work/perf.log"; return 1 ;;
      *) return 1 ;;
    esac
  }
  web_sheet_open > /dev/null || rc=1
  if [ "$clicks" != "$2" ]; then echo "$clicks clicks, not $2"; return 127; fi
  return "$rc"
}
verdict_is 0 "issue 1595: a web sheet that stays takes one click" web_open_of stays 1
verdict_is 0 "issue 1595: a sheet closed because Hyper moved is clicked again" web_open_of "moved stays" 2
verdict_is 1 "issue 1595: a sheet that never shows is red at the first click" web_open_of never 1
verdict_is 1 "issue 1595: a sheet closed for another cause is red, not clicked again" web_open_of "bubble stays" 1
verdict_is 1 "issue 1595: a sheet that goes again with no such mark is red" web_open_of "late stays" 1
verdict_is 1 "issue 1595: a sheet closed at every click is red after three" web_open_of "moved moved moved" 3

update() { setup s3 > /dev/null && panel_update_verdict "$@"; }
verdict_is 0 "AC-16: Hyper kept in all three starts, one panel in each" update "150 590" "150 590" "150 591" "150 590" false true no
verdict_is 1 "AC-16: Hyper back at the bottom centre after the update is red" update "150 590" "464 590" "150 590" "150 590" false true no
verdict_is 1 "AC-16: Hyper moved by the way back is red" update "150 590" "150 590" "464 590" "150 590" false true no
verdict_is 1 "AC-16: Hyper not seen on the return is red" update "150 590" "150 590" "150 590" "" false true no
verdict_is 1 "AC-16: a web sheet drawn after the update is red (two panels, or the old one)" update "150 590" "150 590" "150 590" "150 590" true true no
verdict_is 1 "AC-16: no web sheet on the way back is red (no panel)" update "150 590" "150 590" "150 590" "150 590" false false no
verdict_is 1 "AC-16: the native panel beside the web sheet is red (two panels)" update "150 590" "150 590" "150 590" "150 590" false true yes

no_sheet() { setup s3 > /dev/null && no_web_sheet_verdict "$@"; }
views='[{"kind":"hidden","label":null},{"kind":"card","label":"x"}]'
verdict_is 0 "#1107: no sheet or ask view, no sheet drawn, pill_view gives none" no_sheet "$views" false false '{"ok":null}' '{"ok":{"kind":"card"}}'
verdict_is 0 "#1107: pill_view's other view is not a sheet" no_sheet "$views" false false '{"ok":{"kind":"bead"}}' '{"ok":{"kind":"card"}}'
verdict_is 1 "#1107: a sheet view reaching the page is red" no_sheet '[{"kind":"sheet","label":null}]' false false '{"ok":null}' '{"ok":{"kind":"card"}}'
verdict_is 1 "#1107: the ask label reaching the page is red (⌥Space)" no_sheet '[{"kind":"other","label":"ask"}]' false false '{"ok":null}' '{"ok":{"kind":"card"}}'
verdict_is 1 "#1107: a sheet drawn after the click is red" no_sheet "$views" true false '{"ok":null}' '{"ok":{"kind":"card"}}'
verdict_is 1 "#1107: a sheet drawn after the shortcut is red" no_sheet "$views" false true '{"ok":null}' '{"ok":{"kind":"card"}}'
verdict_is 1 "#1107: pill_view giving a sheet is red" no_sheet "$views" false false '{"ok":{"kind":"sheet"}}' '{"ok":{"kind":"card"}}'
verdict_is 1 "#1107: pill_view unanswered is red" no_sheet "$views" false false '{"pending":true}' '{"ok":{"kind":"card"}}'
verdict_is 1 "#1107: no views recorded is red" no_sheet null false false '{"ok":null}' '{"ok":{"kind":"card"}}'
verdict_is 1 "R-14b, #1107: pill_view giving nothing while the day card shows is red" no_sheet "$views" false false '{"ok":null}' '{"ok":null}'
verdict_is 1 "R-14b, #1107: pill_view giving a sheet while the day card shows is red" no_sheet "$views" false false '{"ok":null}' '{"ok":{"kind":"sheet"}}'
verdict_is 1 "R-14b, #1107: pill_view unanswered while the day card shows is red" no_sheet "$views" false false '{"ok":null}' '{"pending":true}'

verdict_is 0 "AC-8: the ticked row gone and 1 done" on_tree '{"id":"row:task:1"}\n{"id":"done-line","value":"1 done"}\n' panel_folded_verdict task:2
verdict_is 1 "AC-8: the ticked row still there is red" on_tree '{"id":"row:task:2"}\n{"id":"done-line","value":"1 done"}\n' panel_folded_verdict task:2
verdict_is 1 "AC-8: no done line is red" on_tree '{"id":"row:task:1"}\n' panel_folded_verdict task:2

offer() { setup s3 > /dev/null && printf '%b' "$1" > "$work/t.jsonl" && panel_offer_state "$work/t.jsonl" task:7; }
got="$(offer '{"id":"offer:task:7"}\n{"id":"offer-keys:task:7"}\n') $(offer '{"id":"offer:task:7"}\n{"id":"offer_yes:task:7"}\n') $(offer '{"id":"offer:task:8"}\n')"
if [ "$got" = "keys click none" ]; then
  pass "AC-8: the offer reads keys with its ⏎, click only without, none when not under the row"
else
  fail "AC-8: the offer reads keys with its ⏎, click only without, none when not under the row (got $got)"
fi
downs() { setup s3 > /dev/null && printf '%b' "$1" > "$work/t.jsonl" && panel_downs "$work/t.jsonl" "$2"; }
rows='{"id":"row:event:next"}\n{"id":"row:waiting:connector:google:work"}\n{"id":"more"}\n{"id":"row:task:7"}\n{"id":"row:mail:14"}\n'
got="$(downs "$rows" task:7)|$(downs "$rows" event:next)|$(downs "$rows" task:70 || echo none)"
if [ "$got" = "down,down,down|down|none" ]; then
  pass "AC-8: a row is selected with one ↓ per row up to it, counting rows only"
else
  fail "AC-8: a row is selected with one ↓ per row up to it, counting rows only (got $got)"
fi

mail='{"id":"row:mail:14"}\n{"id":"reply:mail:14"}\n{"id":"draft:mail:14"}\n{"id":"more:mail:14"}\n'
verdict_is 0 "AC-8: the selected mail row shows Reply, Draft and ⋯" on_tree "$mail" panel_mail_buttons_verdict mail:14
verdict_is 1 "AC-8: a mail row without ⋯ is red" on_tree '{"id":"reply:mail:14"}\n{"id":"draft:mail:14"}\n' panel_mail_buttons_verdict mail:14
verdict_is 1 "AC-8: another row's buttons are red" on_tree '{"id":"reply:mail:15"}\n{"id":"draft:mail:15"}\n{"id":"more:mail:15"}\n' panel_mail_buttons_verdict mail:14

item() { printf '{"depth":1,"role":"AXMenuItem","title":"%s"}\\n' "$1"; }
menu='{"depth":0,"role":"AXMenu"}\n'"$(item 'Summarise in Chat')$(item 'Open in HyperMe')$(item 'Remind me later')$(item 'Not now')"
verdict_is 0 "AC-8: ⋯ holds its four items, in order" on_tree "$menu" panel_menu_verdict
verdict_is 1 "AC-8: ⋯ in another order is red" on_tree '{"role":"AXMenu"}\n'"$(item 'Not now')$(item 'Open in HyperMe')$(item 'Summarise in Chat')" panel_menu_verdict
verdict_is 1 "AC-8: no menu read is red" on_tree '{"error":"no menu is open"}\n' panel_menu_verdict

# AC-8 (5.6; review of slice 3, critic 2): Summarise in Chat from ⋯.
summ() { setup s3 > /dev/null && panel_summarise_verdict "$@"; }
verdict_is 0 "AC-8: Summarise sends the thread's words, shows its card, writes nothing" summ 0 1 0 false true
verdict_is 0 "AC-8: Summarise after the Draft counts from the Draft's sends" summ 1 2 0 false true
verdict_is 1 "AC-8: no new send of the thread's words for the summary is red" summ 1 1 0 false true
verdict_is 1 "AC-8: unread sends are red" summ "" 1 0 false true
verdict_is 1 "AC-8: a Google write during Summarise is red" summ 0 1 1 false true
verdict_is 1 "AC-8: an unread write count is red" summ 0 1 "" false true
verdict_is 1 "AC-8: the card already shown before Summarise is red" summ 0 1 0 true true
verdict_is 1 "AC-8: no summary card is red" summ 0 1 0 false false

# Owner, 19 December 2026: ⌘Z after the Yes says the GitHub issue is still closed.
still='{"id":"info","value":"The GitHub issue is still closed."}\n'
closes=$'rig-example/demo#7'
verdict_is 0 "owner 19 Dec: ⌘Z after Yes reopens the task, says the issue is still closed, sends nothing" on_tree "$still" panel_still_closed_verdict open "$closes" "$closes"
verdict_is 1 "owner 19 Dec: the task left done is red" on_tree "$still" panel_still_closed_verdict "done" "$closes" "$closes"
verdict_is 1 "owner 19 Dec: no info line is red" on_tree '{"id":"note","value":"The GitHub issue is still closed."}\n' panel_still_closed_verdict open "$closes" "$closes"
verdict_is 1 "owner 19 Dec: a close sent with ⌘Z is red" on_tree "$still" panel_still_closed_verdict open "$closes" "$closes"$'\n'"$closes"
verdict_is 1 "owner 19 Dec: the issue never closed is red" on_tree "$still" panel_still_closed_verdict open "" ""

# Issue #1138: a task ticked while its issue is closed at GitHub is done, with no offer under its row
# and nothing new sent.
shut=$'rig-example/demo#7'
verdict_is 0 "#1138: a closed issue's task ticked shows no offer and sends nothing" on_tree '{"id":"row:task:7"}\n' panel_closed_offer_verdict task:7 "done" "$shut" "$shut"
verdict_is 1 "#1138: an offer under the row of a closed issue is red" on_tree '{"id":"offer:task:7"}\n{"id":"offer_yes:task:7"}\n' panel_closed_offer_verdict task:7 "done" "$shut" "$shut"
verdict_is 1 "#1138: a task left open by the tick is red" on_tree '{"id":"row:task:7"}\n' panel_closed_offer_verdict task:7 open "$shut" "$shut"
verdict_is 1 "#1138: a close sent with the tick is red" on_tree '{"id":"row:task:7"}\n' panel_closed_offer_verdict task:7 "done" "$shut" "$shut"$'\n'"$shut"

# AC-8 (R-11): the Draft panel at the panel's frame, from the reader's frame of "Quick panel" and the
# window server's list (number, pid, owner, layer, on screen, x, y, w, h, name).
frame_case() { # <want> <case> <window list lines>
  local want=$1 name=$2 got=0
  (
    setup s3 > /dev/null
    pid=4242
    printf '{"depth":0,"role":"AXWindow","title":"Quick panel","frame":[500.2,300,420,519.6]}\n{"depth":1,"id":"tab:todo"}\n' > "$work/panel.jsonl"
    printf '%b' "$3" > "$work/windows.tsv"
    panel_frame_verdict "$work/panel.jsonl" "$work/windows.tsv"
  ) > "$scratch/frame.out" 2>&1 || got=1
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (said: $(tr '\n' ' ' < "$scratch/frame.out"))"; fi
}
hyper='7\t4242\thyperme\t25\t1\t700\t800\t96\t96\t\n'
frame_case 0 "AC-8: the Draft panel at the panel's frame, the panel gone" "$hyper"'9\t4242\thyperme\t25\t1\t501\t299\t420\t520\tHyperMe\n'
frame_case 1 "AC-8: the Draft panel elsewhere is red" "$hyper"'9\t4242\thyperme\t25\t1\t560\t300\t420\t520\tHyperMe\n'
frame_case 1 "AC-8: the Draft panel at another size is red" "$hyper"'9\t4242\thyperme\t25\t1\t500\t300\t420\t300\tHyperMe\n'
frame_case 1 "AC-8: the panel still on screen is red" "$hyper"'9\t4242\thyperme\t25\t1\t500\t300\t420\t520\tHyperMe\n8\t4242\thyperme\t25\t1\t500\t300\t420\t520\tQuick panel\n'
frame_case 1 "#1364: a panel that came or went as the list was read is red" "$hyper"'9\t4242\thyperme\t25\t1\t500\t300\t420\t520\tHyperMe\n8\t4242\thyperme\t25\t?\t500\t300\t420\t520\tQuick panel\n'
frame_case 1 "AC-8: the panel's own window does not stand for the Draft panel" '8\t4242\thyperme\t25\t1\t500\t300\t420\t520\tQuick panel\n'
frame_case 1 "AC-8: another app's window at the frame is red" '9\t999\tother\t0\t1\t500\t300\t420\t520\tHyperMe\n'
frame_case 1 "AC-8: a window off screen at the frame is red" '9\t4242\thyperme\t25\t0\t500\t300\t420\t520\tHyperMe\n'
frame_case 1 "AC-8: no window list is red" ''

# AC-8 (R-11): the panel a Draft replaced left because the page drew the Draft, from the perf marks
# written since Draft (`<mark>\t<ns>`).
left() { setup s3 > /dev/null && printf '%b' "$1" > "$work/marks.tsv" && panel_left_verdict "$work/marks.tsv"; }
verdict_is 0 "R-11: the panel leaves on the Draft's first frame" left 'press\t1\ndrawn draft\t5000000000\npanel left drawn\t5000200000\n'
verdict_is 1 "R-11: the panel left by the 250 ms fallback is red" left 'panel left timeout\t5250000000\ndrawn draft\t5300000000\n'
verdict_is 1 "R-11: no drawn draft mark is red (pill_drawn did nothing)" left 'panel left timeout\t5250000000\n'
verdict_is 1 "R-11: a drawn mark with no leaving mark is red" left 'drawn draft\t5000000000\n'
verdict_is 0 "R-11: no bound on drawn to left: 150 ms between them is green" left 'drawn draft\t5000000000\npanel left drawn\t5150000000\n'
leftsays() { setup s3 > /dev/null && printf '%b' "$1" > "$work/marks.tsv" && [[ "$(panel_left_verdict "$work/marks.tsv")" == *"$2"* ]]; }
verdict_is 0 "R-11: the fallback's failure names the Draft asked to drawn time" leftsays 'panel draft asked\t4000000000\npanel left timeout\t4250000000\ndrawn draft\t4300000000\n' 'Draft to drawn draft 300.0 ms'
times() { setup s3 > /dev/null && printf '%b' "$1" > "$work/marks.tsv" && [ "$(panel_left_times "$work/marks.tsv")" = "$2" ]; }
verdict_is 0 "R-11: the measured times are printed as a TAP comment (drawn)" times 'panel draft asked\t4000000000\ndrawn draft\t4500000000\npanel left drawn\t4500200000\n' '# R-11 measured: Draft to drawn draft 500.0 ms, drawn draft to panel left 0.2 ms, mark drawn'
verdict_is 0 "R-11: the measured times name the fallback's mark (timeout)" times 'panel draft asked\t4000000000\npanel left timeout\t4250000000\ndrawn draft\t4300000000\n' '# R-11 measured: Draft to drawn draft 300.0 ms, drawn draft to panel left -50.0 ms, mark timeout'
verdict_is 0 "R-11: a missing mark is printed as none" times 'drawn draft\t5000000000\n' '# R-11 measured: Draft to drawn draft none ms, drawn draft to panel left none ms, mark none'
verdict_is 1 "R-11: no marks file is red" bash -c ". '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_left_verdict '$scratch/none.tsv'"

ten() { # <n tasks> <first kind> <more line>
  local i lines="{\"id\":\"row:$2:x\"}\n"
  for i in $(seq 1 "$1"); do lines="$lines{\"id\":\"row:task:$i\"}\n"; done
  on_tree "$lines{\"id\":\"more\",\"title\":\"$3\"}\n" panel_ten_rows_verdict
}
verdict_is 0 "AC-7: twelve rows show ten, the event line and 2 more in HyperMe" ten 10 event "2 more in HyperMe"
verdict_is 1 "AC-7: eleven rows besides the event line are red" ten 11 event "2 more in HyperMe"
verdict_is 1 "AC-7: no event line first is red" ten 10 task "2 more in HyperMe"
verdict_is 1 "AC-7: another more line is red" ten 10 event "3 more in HyperMe"

# AC-7: To do with nothing. The empty label is an NSTextField, so its words are its value.
empty_line='{"depth":1,"role":"AXStaticText","value":"Nothing to do yet. Ask \\"Hyper, add a task …\\""}\n'
zero='{"depth":1,"id":"count:todo","role":"AXStaticText","value":"0"}\n'
verdict_is 0 "AC-7: an empty To do says its line, shows no count, no rows" on_tree "$empty_line" panel_empty_verdict
verdict_is 0 "AC-7: a count element with no value is no count" on_tree "$empty_line"'{"id":"count:todo","value":""}\n' panel_empty_verdict
verdict_is 1 "AC-7: an empty To do without its line is red" on_tree "" panel_empty_verdict
verdict_is 1 "AC-7: another line is red" on_tree '{"value":"Nothing to do yet."}\n' panel_empty_verdict
verdict_is 1 "AC-7: a count of 0 is red (5.7: only when there is a number)" on_tree "$empty_line$zero" panel_empty_verdict
verdict_is 1 "AC-7: a count that is not 0 is red" on_tree "$empty_line"'{"id":"count:todo","value":"1"}\n' panel_empty_verdict
verdict_is 1 "AC-7: a row with the line is red" on_tree "$empty_line"'{"id":"row:task:1"}\n' panel_empty_verdict
verdict_is 1 "AC-7: a done line with the empty line is red" on_tree "$empty_line"'{"id":"done-line","value":"1 done"}\n' panel_empty_verdict
# AC-7 (5.7): Dictations with an empty history (panel_dictations_empty, start `empty`).
no_dictations='{"depth":1,"role":"AXStaticText","value":"No dictations yet"}\n'
verdict_is 0 "AC-7: an empty Dictations says its line and has no row" on_tree "$no_dictations" panel_dictations_empty_verdict 0
verdict_is 1 "AC-7: Dictations without its empty line is red" on_tree "" panel_dictations_empty_verdict 0
verdict_is 1 "AC-7: To do's empty line on Dictations is red" on_tree "$empty_line" panel_dictations_empty_verdict 0
verdict_is 1 "AC-7: a dictation row with the empty line is red" on_tree "$no_dictations"'{"id":"row:dictation:1"}\n' panel_dictations_empty_verdict 0
verdict_is 1 "AC-7: a start whose history is not empty proves nothing" on_tree "$no_dictations" panel_dictations_empty_verdict 2
verdict_is 1 "AC-7: no answer from the store proves nothing" on_tree "$no_dictations" panel_dictations_empty_verdict ""
# #1333: History with history off (history_off_loads_in_pages, start `historyoff`).
pages_say() { # <the line under the first page> <the line under the last>
  setup failedpages > /dev/null
  history_pages_verdict "$@"
}
verdict_is 0 "#1333: a first page with more to scroll to, then the end, is ok" pages_say "Scroll for more" ""
verdict_is 1 "#1333: every failed dictation listed at once is red" pages_say "" ""
verdict_is 1 "#1333: a list that never ends is red" pages_say "Scroll for more" "Scroll for more"
verdict_is 1 "#1333: a page with no line under the list is red" pages_say nothing nothing
list_is() { # <height now> <height before>: whether another page came in
  setup failedpages > /dev/null
  history_height() { echo "$height"; }
  local height=$1
  history_grew "$2"
}
verdict_is 0 "#1333: a list twice as tall after a delete has another page" list_is 6000 3000
verdict_is 1 "#1333: a list one row shorter after a delete has no other page" list_is 2940 3000
verdict_is 1 "#1333: no height read is red" list_is "" 3000
verdict_is 1 "#1333: no height read before the delete is red" list_is 6000 null
goes_on() { list_is 6000 null || true; }
verdict_is 0 "#1333: no height read before the delete does not end the run" goes_on
history_off_seed() { # the default config's sections, then the seed: what the store and config hold
  local dir="$scratch/historyoff" db="$scratch/historyoff/history/history.sqlite3"
  setup failedpages > /dev/null
  mkdir -p "$dir/history/audio"
  printf '[dictation]\nenabled = true\n[history]\n# Kept.\nenabled = true\nretention_days = 30\n[other]\nenabled = true\n' > "$dir/config.toml"
  sqlite3 "$db" "CREATE TABLE dictations (id INTEGER PRIMARY KEY, started_ms INTEGER NOT NULL, finished_ms INTEGER, app TEXT, language TEXT, text TEXT, state TEXT NOT NULL, message TEXT, audio_bytes INTEGER NOT NULL DEFAULT 0)"
  history_off_seeded "$dir" || return 1
  grep -c '^enabled = false' "$dir/config.toml"
  grep -A2 '^\[history\]' "$dir/config.toml" | tail -1
  sqlite3 "$db" "SELECT count(*), max(id), count(DISTINCT started_ms), sum(state = 'failed'),
    (SELECT id FROM dictations ORDER BY started_ms DESC LIMIT 1) FROM dictations WHERE finished_ms > (strftime('%s', 'now') - 3600) * 1000"
  find "$dir/history/audio" -name '*.wav' -size +44c | grep -c .
}
got=$(history_off_seed | tr '\n' ' ')
if [ "$got" = "1 enabled = false 120|120|120|120|120 120 " ]; then
  pass "#1333: the start has history off and 120 failed dictations of the last hour, with audio"
else
  fail "#1333: the start has history off and 120 failed dictations of the last hour, with audio (got '$got')"
fi
if (setup failedpages > /dev/null && printf '[other]\nenabled = true\n' > "$scratch/no-history.toml" && ! history_off_config "$scratch/no-history.toml"); then
  pass "#1333: a config with no history setting fails the start"
else
  fail "#1333: a config with no history setting fails the start"
fi
# #1486: a dictation cancelled after the release (esc_after_the_release_can_be_undone).
cancelled_is() { (setup cancelled > /dev/null; cancelled_verdict "$1"); }
verdict_is 0 "#1486 AC-3: cancelled, with its sound and no words, is green" cancelled_is "failed|Cancelled|1|0"
verdict_is 1 "#1486 AC-3: cancelled without its sound is red" cancelled_is "failed|Cancelled|0|0"
verdict_is 1 "#1486 AC-3: words that came by themselves are red" cancelled_is "done||1|1"
verdict_is 1 "#1486 AC-3: no row is red" cancelled_is ""
# #1539: what is left of a dictation with history off (left_of), over the store seeded above.
left_reads() { # <id> <want>
  (
    setup leftof > /dev/null
    data_dir="$scratch/leftof-data"
    mkdir -p "$data_dir"
    cp -R "$scratch/historyoff/history" "$data_dir/"
    sqlite3 "$data_dir/history/history.sqlite3" "DELETE FROM dictations WHERE id IN (2, 3)"
    rm "$data_dir/history/audio/3.wav"
    left_is "$1" "$2"
  )
}
verdict_is 0 "#1539: a dictation with its row and its sound is seen" left_reads 1 "1|1"
verdict_is 0 "#1539: a sound file left without its row is seen" left_reads 2 "0|1"
verdict_is 0 "#1539: a dictation wholly gone is seen" left_reads 3 "0|0"
verdict_is 1 "#1539: a sound file left is not gone" left_reads 2 "0|0"
# #1583: Undo while a card comes (undo_despite), with a stand-in for the pill and the inserts.
undo_stays() { # <Undo still there: 0 or 1> <how the insert ended> <the card shows after: 0 or 1>
  (
    kept=$1 ended=$2 shows=$3
    setup "undostays-$1-$2-$3" > /dev/null
    : > "$work/inserts"
    cancel_after_release() { :; }
    speech_hold() { :; }
    undo_shown() { :; }
    pill_view_now() { echo '{"ok":{"kind":"card"}}'; }
    undo_clicked() {
      [ "$kept" = 1 ] || return 1
      [ "$ended" = none ] || echo "$ended 40" >> "$work/inserts"
    }
    insert_times() { cat "$work/inserts"; }
    alert_up() { [ "$shows" = 1 ]; }
    undo_despite "Good morning" touch "$work/came"
    echo "$fault"
    [ -z "$fault" ] && [ -e "$work/came" ]
  )
}
verdict_is 0 "#1583: Undo kept, its words pasted and the card after it is ok" undo_stays 1 pasted 1
verdict_is 1 "#1583: a card in Undo's place is red" undo_stays 0 pasted 1
verdict_is 1 "#1583: an Undo that gives nothing back is red" undo_stays 1 none 1
verdict_is 1 "#1583: words only copied are red" undo_stays 1 copied 1
verdict_is 1 "#1583: a card that never comes after Undo is red" undo_stays 1 pasted 0
morning_said() { # <morning cards the app noted that day>
  (
    setup "morningsaid-$1" > /dev/null
    noted=$1
    presence() { :; }
    task_db() { echo "$noted"; }
    morning_comes 2026-12-28
  )
}
verdict_is 0 "#1583: a morning card noted that day has come" morning_said 1
verdict_is 1 "#1583: none noted means it had not come" morning_said 0
# #1455: a search typed during a slow read, with a stand-in for the page and the rig's hold.
slow_search() { # <rows while held> <the page reads the search once let go: yes or no>
  (
    before=$1 reads=$2
    setup "slowsearch-$1-$2" > /dev/null
    in_history_db() { true; }
    open_home() { echo held > "$work/hold"; }
    gone_home() { :; }
    shot() { :; }
    history_rows() { echo "$before"; }
    history_search() { echo "$1" > "$work/typed"; }
    history_found() { [ "$reads" = yes ] && [ "$(cat "$work/hold")" = off ] && [ "$(cat "$work/typed")" = "$1" ]; }
    rig_get() { [ "$(cat "$work/hold")" = held ] && echo '{"held":true}' || echo '{"held":false}'; }
    rig_post() {
      echo "${1##*/}" > "$work/hold"
      [ "${1##*/}" = on ] && echo '{"hold_history":true}' || echo '{"hold_history":false}'
    }
    a_search_typed_during_a_slow_read_is_listed > /dev/null
    grep -q '^ok a_search_typed_during_a_slow_read_is_listed$' "$tap"
  )
}
verdict_is 0 "#1455: a search typed during a slow read and listed once it ends is ok" slow_search 0 yes
verdict_is 1 "#1455: a search nothing reads is red" slow_search 0 no
verdict_is 1 "#1455: rows on the page while one is held are red" slow_search 2 yes
# #1429: the rebuild nothing waits for (a_dictation_does_not_wait_for_the_rebuild, start `rebuild`).
rebuild_says() { # <pressed> <dictated> <words gone> <to-dos left>
  setup rebuild > /dev/null
  [ -z "$(rebuild_verdict "$@")" ]
}
verdict_is 0 "#1429: a dictation done while the rebuild holds the stores is ok" rebuild_says 100 104 135 10000
verdict_is 1 "#1429: a dictation done only after the rebuild is red" rebuild_says 100 136 135 10000
verdict_is 1 "#1429: a dictation done just as the stores were free is red" rebuild_says 100 134 135 10000
verdict_is 1 "#1429: a rebuild that was not held is red" rebuild_says 100 103 104 10000
verdict_is 1 "#1429: a press before the rebuild proves nothing" rebuild_says 100 104 141 10000
verdict_is 1 "#1429: a to-do lost in the rebuild is red" rebuild_says 100 104 135 9999
# The whole check over two old stores as the app makes them, on a clock of its own: the dictation is
# done at once, and 35 s after the press the named stores are rebuilt, as the app's starts do. A start
# that is taken out leaves its store as it was, and the check is red.
rebuild_run() { # <stores rebuilt...>
  local dir store
  setup rebuildrun > /dev/null
  dir="$work/data"
  reply="Thanks, Thursday at one works."
  rm -f "$dir"/*.sqlite* "$work/rebuilt"
  sqlite3 "$dir/hyperme.sqlite3" "PRAGMA journal_mode = WAL; CREATE TABLE task (id INTEGER PRIMARY KEY, title TEXT NOT NULL,
    notes TEXT, status TEXT NOT NULL, created_at INTEGER NOT NULL, finished_at INTEGER, arrived_day TEXT NOT NULL)" > /dev/null
  sqlite3 "$dir/dictionary.sqlite" "CREATE TABLE entry (id INTEGER PRIMARY KEY, written TEXT NOT NULL,
    position INTEGER NOT NULL, source TEXT NOT NULL, created_ms INTEGER NOT NULL, uses INTEGER NOT NULL DEFAULT 0)"
  old_stores_seeded "$dir" || { echo "not seeded"; return 1; }
  echo 0 > "$work/clock"
  rebuilt=("$@")
  date() { cat "$work/clock"; }
  sleep() {
    local by=$1
    if [ "$by" != 65 ]; then by=1; fi
    echo $(($(cat "$work/clock") + by)) > "$work/clock"
    if [ "$(cat "$work/clock")" -ge 100 ] && [ ! -e "$work/rebuilt" ]; then
      : > "$work/rebuilt"
      for store in ${rebuilt[@]+"${rebuilt[@]}"}; do sqlite3 "$work/data/$store" "VACUUM"; done
    fi
  }
  press() { true; }
  forbidden_lines() { :; }
  newest_done_text() { echo "$reply"; }
  a_dictation_does_not_wait_for_the_rebuild > /dev/null
  grep -v 'after the press' "$tap" | tr -s '\n ' ' '
}
rebuild_run_says() { # <case> <what the check prints> <stores rebuilt...>
  local name=$1 want=$2 got
  shift 2
  got=$(rebuild_run "$@")
  if [ "$got" = "$want " ]; then pass "$name"; else fail "$name (got '$got')"; fi
}
check=a_dictation_does_not_wait_for_the_rebuild
rebuild_run_says "#1429: both stores rebuilt is ok" "ok $check" hyperme.sqlite3 dictionary.sqlite
rebuild_run_says "#1429: the dictionary's rebuild not started is red" \
  "not ok $check # the deleted words are still in dictionary.sqlite" hyperme.sqlite3
rebuild_run_says "#1429: the to-dos' rebuild not started is red" \
  "not ok $check # the deleted words are still in hyperme.sqlite3" dictionary.sqlite
rebuild_run_says "#1429: no rebuild started is red" "not ok $check # the deleted words are still in both files"
# The same with the morning card of the next workday (start `rebuildmorning`): the rebuild ends 35 s after
# the press, and <dictated> is how long after the press the text came. The card goes 60 s after it rose, as
# the app's does (CARD_LINGER_MS): held for the store's whole minute it was gone at the press (run 52261571567).
morning_run() { # <card noted: 0 or 1> <card up at the press: yes or no> <s: dictated> <to-dos left> [store not rebuilt]
  local noted=$1 stays=$2 after=$3 left=$4 not=${5:-}
  setup morningrun > /dev/null
  reply="Thanks, Thursday at one works."
  echo 0 > "$work/clock"
  rm -f "$work/pressed" "$work/rose"
  date() { case "$*" in +%s) cat "$work/clock" ;; *) echo 2026-12-29 ;; esac; }
  sleep() {
    local by=$1
    case "$by" in [0-9] | *.*) by=1 ;; esac
    echo $(($(cat "$work/clock") + by)) > "$work/clock"
  }
  since() { [ -e "$work/pressed" ] && [ $(($(cat "$work/clock") - $(cat "$work/pressed"))) -ge "$1" ]; }
  next_workday() { echo 1000; }
  alert_go() { [ "$1" = 1000 ] && cat "$work/clock" > "$work/rose"; }
  presence() { :; }
  clear_pill() { :; }
  pill_text() { echo "the pill"; }
  morning_up() {
    [ "$noted" = 1 ] && [ $(($(cat "$work/clock") - $(cat "$work/rose"))) -lt "$([ "$stays" = yes ] && echo 60 || echo 5)" ]
  }
  task_db() { case "$1" in *day_log*) echo "$noted" ;; *) echo "$left" ;; esac; }
  press() { cat "$work/clock" > "$work/pressed"; }
  newest_done_text() { if since "$after"; then echo "$reply"; fi; }
  words_left() { if since 35; then echo "$not"; else echo "$OLD_STORES"; fi; }
  forbidden_lines() { :; }
  a_dictation_after_the_morning_card_does_not_wait_for_the_rebuild > /dev/null
  # What it says of a good way there is not the verdict.
  grep -v 'the key is pressed\|after the press' "$tap" | tr -s '\n ' ' '
}
morning_run_says() { # <case> <what the check prints> <morning_run's...>
  local name=$1 want=$2 got
  shift 2
  got=$(morning_run "$@")
  if [ "$got" = "$want " ]; then pass "$name"; else fail "$name (got '$got')"; fi
}
check=a_dictation_after_the_morning_card_does_not_wait_for_the_rebuild
morning_run_says "#1429: a dictation done with the morning card up and the stores held is ok" "ok $check" 1 yes 3 10000
morning_run_says "#1429: no morning card is red" \
  "not ok $check # no morning card at 8:00 of the next workday: the pill" 0 yes 3 10000
morning_run_says "#1429: a morning card gone before the press is red" \
  "not ok $check # the morning card was gone before the key was pressed: the pill" 1 no 3 10000
morning_run_says "#1429: with the card, a dictation that waited for the stores is red" \
  "not ok $check # the dictation was done at 101, not well before the rebuild's end at 101" 1 yes 36 10000
morning_run_says "#1429: with the card, a to-do lost is red" \
  "not ok $check # 9999 to-dos after the rebuild, not 10000" 1 yes 3 9999
morning_run_says "#1429: with the card, the to-dos' rebuild not started is red" \
  "not ok $check # the deleted words are still in hyperme.sqlite3" 1 yes 3 10000 hyperme.sqlite3
morning_run_says "#1429: with the card, the dictionary's rebuild not started is red" \
  "not ok $check # the deleted words are still in dictionary.sqlite" 1 yes 3 10000 dictionary.sqlite
rebuild_holds() { setup rebuildholds > /dev/null; [ "$(rebuild_hold_ms_of "$1")" = "$2" ]; }
verdict_is 0 "#1429: the start with the morning card holds the stores too" rebuild_holds rebuildmorning 40000
verdict_is 0 "#1429: any other start holds nothing" rebuild_holds main ""
# Issue 1261: Retry in the menu-bar menu (a_failed_dictation_offers_retry_in_the_menu).
tray_menu() { # <status line> <Retry enabled> [the menu's frame: closed when its size is 0]
  printf '%s' '{"depth":0,"role":"AXMenuBarItem","frame":[900,0,24,24]}\n{"depth":1,"role":"AXMenu","frame":'"${3:-[755,31,250,272]}"'}\n{"depth":2,"role":"AXMenuItem","title":"'"$1"'","enabled":false}\n{"depth":2,"role":"AXMenuItem","title":"Copy last dictation","enabled":true}\n{"depth":2,"role":"AXMenuItem","title":"Retry last dictation","enabled":'"$2"'}\n'
}
verdict_is 0 "#1261 AC-1: after a failure Retry is enabled and the top line says why" on_tree "$(tray_menu 'Speech: the rig failed it' true)" tray_failed_verdict
verdict_is 1 "#1261 AC-3: after a failure Retry greyed out is red" on_tree "$(tray_menu 'Speech: the rig failed it' false)" tray_failed_verdict
verdict_is 1 "#1261 AC-1: after a failure a top line saying Ready is red" on_tree "$(tray_menu Ready true)" tray_failed_verdict
verdict_is 0 "#1261 AC-2: after the retry Retry is greyed out and the top line says Ready" on_tree "$(tray_menu Ready false)" tray_done_verdict
verdict_is 1 "#1261 AC-3: after the retry Retry still enabled is red" on_tree "$(tray_menu Ready true)" tray_done_verdict
verdict_is 1 "#1261 AC-2: after the retry the failure still on the top line is red" on_tree "$(tray_menu 'Speech: the rig failed it' false)" tray_done_verdict
verdict_is 1 "#1261: a menu without Retry is red" on_tree '{"depth":1,"role":"AXMenu"}\n{"depth":2,"role":"AXMenuItem","title":"Ready","enabled":false}\n' tray_done_verdict
verdict_is 1 "#1261: Retry with no state read is red, not greyed out" on_tree '{"depth":2,"role":"AXMenuItem","title":"Ready","enabled":false}\n{"depth":2,"role":"AXMenuItem","title":"Retry last dictation"}\n' tray_done_verdict
verdict_is 1 "#1261: a closed menu is red" on_tree '{"depth":0,"role":"AXMenuBarItem","frame":[900,0,24,24]}\n' tray_done_verdict
if [ "$(on_tree "$(tray_menu Ready true)" tray_point)" = "912 12" ]; then
  pass "#1261: the click goes to the middle of the menu-bar icon"
else
  fail "#1261: the click goes to the middle of the menu-bar icon"
fi
verdict_is 1 "#1261: no icon read gives no point to click" on_tree '{"error":"the app has no menu-bar icon"}\n' tray_point
# Run 51188668284: once opened, a closed menu keeps its items for a reader, with a size of 0.
tray_seen() { # <lines> <function>
  (
    setup s3 > /dev/null
    mkdir -p "$work/panel"
    printf '%b' "$1" > "$work/panel/tray.jsonl"
    tray_read() { true; }
    "$2"
  )
}
verdict_is 0 "#1261: a menu with a size on screen is open" tray_seen "$(tray_menu Ready false)" tray_opened
verdict_is 1 "#1261: a menu of size 0 is not open, its items still listed" tray_seen "$(tray_menu Ready false '[0,768,0,0]')" tray_opened
verdict_is 0 "#1261: a menu of size 0 is closed" tray_seen "$(tray_menu Ready false '[0,768,0,0]')" tray_closed
verdict_is 1 "#1261: a menu with a size on screen is not closed" tray_seen "$(tray_menu Ready false)" tray_closed
# The whole test, with stand-ins for the app: green as the app is, red with set_retry's two values
# flipped (AC-3), and red when Retry is chosen and nothing is retried.
retry_run() { # <enabled after a failure> <enabled after the retry> <state after Retry>
  (
    offered=$1 after=$2 next=$3
    setup "tray-$1-$2-$3" > /dev/null
    RIG_READER=stand-in
    pid=1
    # The app: a dictation's state, the menu's lines (new only once the pill settled), the menu
    # open only after a click on the icon, and speech that fails while the fault is on.
    echo none > "$work/state"
    tray_menu Ready false > "$work/shown"
    speech_fault() { echo "$1" > "$work/fault"; }
    heard() { if [ "$(cat "$work/fault")" = on ]; then echo failed; else echo "$next"; fi > "$work/state"; }
    press() { heard; }
    newest_failed() { if [ "$(cat "$work/state")" = failed ]; then echo 7; else echo 0; fi; }
    dictation_state() { cat "$work/state"; }
    pill_settled() {
      if [ "$(cat "$work/state")" = failed ]; then tray_menu "Speech: no" "$offered"; else tray_menu Ready "$after"; fi > "$work/shown"
    }
    clear_pill() { :; }
    real_gesture() {
      case "$*" in "click 912 12") touch "$work/open" "$work/opened" ;; "key escape hid") rm -f "$work/open" ;; esac
    }
    tray_read() {
      if [ -e "$work/open" ]; then
        printf '%b' "$(cat "$work/shown")"
      elif [ -e "$work/opened" ]; then
        printf '%b' "$(sed 's/\[755,31,250,272\]/[0,768,0,0]/' "$work/shown")"
      else
        echo '{"depth":0,"role":"AXMenuBarItem","frame":[900,0,24,24]}'
      fi > "$work/panel/tray.jsonl"
    }
    tray_choose() { [ -e "$work/open" ] && rm "$work/open" && heard; }
    a_failed_dictation_offers_retry_in_the_menu > /dev/null 2>&1
    grep -E '^(not )?ok ' "$tap"
    if [ -e "$work/open" ]; then echo "the menu was left open"; fi
  )
}
retry_is() { # <want: ok|not ok> <name> <retry_run args...>
  local got
  got=$(retry_run "$3" "$4" "$5")
  if [ "$got" = "$1 a_failed_dictation_offers_retry_in_the_menu" ]; then pass "$2"; else fail "$2 (said: $got)"; fi
}
retry_is ok "#1261: enabled after the failure, greyed out after the retry: green" true false "done"
retry_is "not ok" "#1261 AC-3: the two values flipped are red" false true "done"
retry_is "not ok" "#1261 AC-3: only the value after the retry flipped is red" true true "done"
retry_is "not ok" "#1261 AC-3: only the value after the failure flipped is red" false false "done"
retry_is "not ok" "#1261 AC-2: Retry chosen and the dictation still failed is red" true false failed
# AC-7 (5.7, R-9): Dictations follows a new dictation (panel_dictations_follow_new_ones).
dict_tab='{"depth":1,"id":"tab:dictations","role":"AXRadioButton","title":"Dictations","value":1}\n'
todo_tab='{"depth":1,"id":"tab:todo","role":"AXRadioButton","title":"To do","value":1}\n'
new_first='{"depth":2,"id":"row:dictation:9"}\n{"depth":2,"id":"row:dictation:8"}\n'
old_first='{"depth":2,"id":"row:dictation:8"}\n{"depth":2,"id":"row:dictation:7"}\n'
verdict_is 0 "AC-7: Dictations shown with the new dictation first" on_tree "$dict_tab$new_first" panel_first_dictation_verdict 9 now
verdict_is 1 "AC-7: the old rows first is red" on_tree "$dict_tab$old_first" panel_first_dictation_verdict 9 now
verdict_is 1 "AC-7: no rows is red" on_tree "$dict_tab" panel_first_dictation_verdict 9 now
verdict_is 1 "AC-7: To do shown is red" on_tree "$todo_tab$new_first" panel_first_dictation_verdict 9 now
# The panel as the app has it: card_dismiss closes it as a click on Hyper does, with a fade during
# which it still reads as open and a click opens it again (#1271). With <click> `dead` a click on
# the open panel does nothing. Runs <function...> with the panel open, after dictation 8, then
# prints the tap's results and the panel's last state.
fading_panel() { # <click: closes|dead> <function...>
  (
    setup "fading-$1-$2" > /dev/null
    click=$1
    shift
    mkdir -p "$work/panel"
    echo open > "$work/state"
    echo 8 > "$work/newest"
    panel_read() {
      case "$(cat "$work/state")" in
        open) ;;
        fading) echo faded > "$work/state" ;;
        *) echo closed > "$work/state"; return 1 ;;
      esac
      printf '%b' "$dict_tab{\"depth\":2,\"id\":\"row:dictation:$(cat "$work/newest")\"}\n" > "$work/panel/tree.jsonl"
    }
    invoke() { if [ "$2" = card_dismiss ] && [ "$(cat "$work/state")" = open ]; then echo fading > "$work/state"; fi; }
    answer() { echo '{"ok":null}'; }
    rig_post() {
      [ "$1" = /rig/bubble-click ] || return 0
      if [ "$(cat "$work/state")" != open ]; then
        echo open > "$work/state"
      elif [ "$click" = closes ]; then
        echo fading > "$work/state"
      fi
    }
    panel_dictations() { panel_read; }
    newest_done() { cat "$work/newest"; }
    press() { echo $(($(cat "$work/newest") + 1)) > "$work/newest"; }
    not_busy() { true; }
    "$@" > /dev/null 2>&1
    grep -oE '^(not )?ok ' "$tap"
    if panel_read && panel_read; then echo open; else echo closed; fi
  ) | tr -d '\n'
}
cleared_and_closed() { clear_panel; panel_close; }
panel_ends() { # <want> <name> <click> <function>
  local got
  got=$(fading_panel "$3" "$4")
  if [ "$got" = "$1" ]; then pass "$2"; else fail "$2 (said: $got)"; fi
}
panel_ends closed "clear_panel, then panel_close: no click lands on the fade and opens the panel again" closes cleared_and_closed
if grep -A1 '^ *clear_pill$' "$root/scripts/rig-e2e-lib.sh" | grep -q '^ *panel_close$'; then
  fail "no test closes the panel right after clear_pill, which leaves it fading"
else
  pass "no test closes the panel right after clear_pill, which leaves it fading"
fi
panel_ends "ok closed" "AC-7: a click on Hyper closes the panel right after a dictation: green" closes panel_dictations_follow_new_ones
panel_ends "not ok closed" "AC-7: a click on Hyper that leaves the panel open after a dictation is red" dead panel_dictations_follow_new_ones

# AC-7 (frames A and C): the header's date and Open in HyperMe.
day='{"id":"date","role":"AXStaticText","value":"Thursday 17 December"}\n'
home='{"id":"open-home","role":"AXButton","title":"Open in HyperMe ⌘↑"}\n'
verdict_is 0 "AC-7: the header says the day and has Open in HyperMe" on_tree "$day$home" panel_header_verdict "Thursday 17 December"
verdict_is 1 "AC-7: another day in the header is red" on_tree "$day$home" panel_header_verdict "Friday 18 December"
verdict_is 1 "AC-7: an empty header date is red" on_tree '{"id":"date","value":""}\n'"$home" panel_header_verdict "Thursday 17 December"
verdict_is 1 "AC-7: a header without Open in HyperMe is red" on_tree "$day" panel_header_verdict "Thursday 17 December"
verdict_is 0 "AC-7: the header's day is Rust's long form" bash -c "tap=/dev/null; . '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_today | grep -qE '^(Mon|Tues|Wednes|Thurs|Fri|Satur|Sun)day [1-9][0-9]? (January|February|March|April|May|June|July|August|September|October|November|December)\$'"

# AC-7 (frames A and C): the event card's line says when it starts.
card='{"id":"row:event:event-standup","role":"AXGroup"}\n'
soon() { on_tree "$card{\"id\":\"soon:event:event-standup\",\"value\":\"$1\"}\n" panel_soon_verdict; }
verdict_is 0 "AC-7: the event card says in 45 min" soon "in 45 min"
verdict_is 0 "AC-7: the event card says now · until 10:00" soon "now · until 10:00"
verdict_is 1 "AC-7: an event card without its line is red" on_tree "$card" panel_soon_verdict
verdict_is 1 "AC-7: an event card that says 09:30 is red" soon "09:30"
verdict_is 1 "AC-7: no event card is red" on_tree '{"id":"row:task:1"}\n' panel_soon_verdict

# AC-7 (7.6, frame C): a read of To do that failed, then Retry.
failed='{"id":"note","role":"AXStaticText","value":"Couldn'"'"'t read your to-do list."}\n'
retry='{"id":"retry","role":"AXButton","title":"Retry"}\n'
verdict_is 0 "AC-7: a failed read says so with Retry" on_tree "$failed$retry" panel_read_failed_verdict
verdict_is 1 "AC-7: a failed read without Retry is red" on_tree "$failed" panel_read_failed_verdict
verdict_is 1 "AC-7: an action's red line is not the read's" on_tree '{"id":"note","value":"Couldn'"'"'t reach Gmail."}\n'"$retry" panel_read_failed_verdict
verdict_is 1 "AC-7: no red line is red" on_tree "$retry" panel_read_failed_verdict
verdict_is 0 "AC-7: after Retry the tasks are back, the line and Retry gone" on_tree '{"id":"row:task:3"}\n' panel_read_back_verdict
verdict_is 1 "AC-7: the red line still there after Retry is red" on_tree "$failed"'{"id":"row:task:3"}\n' panel_read_back_verdict
verdict_is 1 "AC-7: Retry still there after Retry is red" on_tree "$retry"'{"id":"row:task:3"}\n' panel_read_back_verdict
verdict_is 1 "AC-7: no task back after Retry is red" on_tree '{"id":"row:waiting:connector:work"}\n' panel_read_back_verdict

# Spec 1049 AC-7 (Dictations, slice 4): the rows, a copy, ⌘↵, Retry and History. Red cases first.
long=$(setup s4 > /dev/null && echo "$DICTATION_LONG")
shown='{"id":"tab:dictations","value":1}\n'
failed_row='{"depth":2,"id":"row:dictation:3","title":"Speech failed","frame":[0,0,300,28]}\n{"depth":3,"id":"retry:dictation:3","role":"AXButton","title":"Retry"}\n'
long_row='{"depth":2,"id":"row:dictation:2","title":"'"$long"'","frame":[0,30,300,28]}\n'
short_row='{"depth":2,"id":"row:dictation:1","title":"The lighthouse keeper waved.","frame":[0,60,300,28]}\n'
rows() { on_tree "$1" panel_dictations_verdict 3 2 1; }
verdict_is 1 "AC-7: Dictations not shown is red" rows '{"id":"tab:todo","value":1}\n'"$failed_row$long_row$short_row"
verdict_is 1 "AC-7: rows not newest first are red" rows "$shown$failed_row$short_row$long_row"
verdict_is 1 "AC-7: a long row without its whole text is red" rows "$shown$failed_row"'{"depth":2,"id":"row:dictation:2","title":"The quarterly review ran…","frame":[0,30,300,28]}\n'"$short_row"
verdict_is 1 "AC-7: a failed row without Retry is red" rows "$shown"'{"depth":2,"id":"row:dictation:3","title":"Failed","frame":[0,0,300,28]}\n'"$long_row$short_row"
verdict_is 1 "AC-7: Retry on a done row is red" rows "$shown$failed_row$long_row"'{"id":"retry:dictation:2"}\n'"$short_row"
verdict_is 0 "AC-7: Dictations newest first, whole texts, Retry on the failed one" rows "$shown$failed_row$long_row$short_row"
copy() { setup s4 > /dev/null && panel_copy_verdict "$@"; }
verdict_is 1 "AC-7: a copy that left the clipboard as it was is red" copy "marker" "The lighthouse keeper waved." Copied
verdict_is 1 "AC-7: a copy without Copied on the info line is red" copy "The lighthouse keeper waved." "The lighthouse keeper waved." ""
verdict_is 0 "AC-7: a copy puts the text on the clipboard and says Copied" copy "The lighthouse keeper waved." "The lighthouse keeper waved." Copied
paste() { setup s4 > /dev/null && panel_paste_verdict "$@"; }
verdict_is 1 "AC-7: ⌘↵ that left the copy's Copied is red" paste Copied
verdict_is 1 "AC-7: ⌘↵ with an empty info line is red" paste ""
verdict_is 0 "AC-7: ⌘↵ says Pasted" paste Pasted
verdict_is 0 "AC-7: ⌘↵ with no app in front says home_paste's notice" paste "Copied: there was no app to paste into"
retried_row='{"depth":2,"id":"row:dictation:3","title":"Meet me at the harbour at six."}\n'
retried() { on_tree "$1" panel_retried_verdict 3 "$2"; }
verdict_is 1 "AC-7: Retry still on the row after Retry is red" retried "$retried_row"'{"depth":3,"id":"retry:dictation:3"}\n' "Meet me at the harbour at six."
verdict_is 1 "AC-7: a row still saying Retrying… is red" retried "$retried_row"'{"depth":3,"role":"AXStaticText","value":"Retrying…"}\n' "Meet me at the harbour at six."
verdict_is 1 "AC-7: a store text other than the stand-in's is red" retried "$retried_row" "Failed"
verdict_is 1 "AC-7: a row still saying the failure is red" retried '{"depth":2,"id":"row:dictation:3","title":"Speech failed"}\n' "Meet me at the harbour at six."
verdict_is 0 "AC-7: after Retry the row is done with the stand-in's words" retried "$retried_row"'{"depth":3,"role":"AXStaticText","value":"12:04"}\n' "Meet me at the harbour at six."
note_of() { on_tree '{"depth":2,"id":"row:dictation:3","title":"Speech failed"}\n{"depth":3,"role":"AXStaticText","value":"Retrying…"}\n{"depth":2,"id":"row:dictation:2","title":"x"}\n{"depth":3,"role":"AXStaticText","value":"09:42"}\n' panel_row_note "$1"; }
if [ "$(note_of row:dictation:3)|$(note_of row:dictation:2)|$(note_of row:dictation:9)" = "Retrying…|09:42|" ]; then
  pass "AC-7: a row's note is its own text, not the next row's"
else
  fail "AC-7: a row's note is its own text, not the next row's (got $(note_of row:dictation:3)|$(note_of row:dictation:2)|$(note_of row:dictation:9))"
fi
history() { setup s4 > /dev/null && panel_history_verdict "$@"; }
verdict_is 1 "AC-7: History opened elsewhere than the item is red" history "#history" 4 yes
verdict_is 1 "AC-7: the panel still open after History is red" history "#history/4" 4 no
verdict_is 0 "AC-7: a double-click opens History at the item and closes the panel" history "#history/4" 4 yes

# Spec 1049 slice 5 (AC-7's Chat part, AC-10, AC-10a, #1107): each verdict green and red.
chat_tab='{"id":"tab:chat","value":1,"frame":[0,40,60,20]}\n'
todo_shown='{"id":"tab:todo","value":1,"frame":[0,40,60,20]}\n'
box_at='{"id":"ask","role":"AXTextField","value":"","frame":[0,400,300,30]}\n'
newest_in='{"id":"turn:3","value":"You can read about leap years at https://docs.example.com/leap-years. Any good almanac has them too.","frame":[0,300,300,60]}\n'
oldest_above='{"id":"turn:1","value":"The tallest…","frame":[0,-200,300,60]}\n'
chat_buttons='{"id":"chat:new"}\n{"id":"chat:older","title":"Older chats in HyperMe"}\n'
a3="You can read about leap years at https://docs.example.com/leap-years. Any good almanac has them too."
thread_ok="$chat_tab$box_at$newest_in$oldest_above$chat_buttons"
verdict_is 0 "AC-7 (5.7): Chat shows the thread scrolled to its newest turn, with New and Older chats" on_tree "$thread_ok" panel_chat_thread_verdict 3 1 "$a3"
verdict_is 0 "AC-7 (5.7): the oldest turn not drawn at all is scrolled out" on_tree "$chat_tab$box_at$newest_in$chat_buttons" panel_chat_thread_verdict 3 1 "$a3"
verdict_is 1 "AC-7 (5.7): To do shown is red" on_tree "$todo_shown$box_at$newest_in$oldest_above$chat_buttons" panel_chat_thread_verdict 3 1 "$a3"
verdict_is 1 "AC-7 (5.7): the newest answer below the box (not scrolled to it) is red" on_tree "$chat_tab$box_at"'{"id":"turn:3","value":"'"$a3"'","frame":[0,420,300,60]}\n'"$chat_buttons" panel_chat_thread_verdict 3 1 "$a3"
verdict_is 1 "AC-7 (5.7): the oldest answer still in view is red" on_tree "$chat_tab$box_at$newest_in"'{"id":"turn:1","value":"The tallest…","frame":[0,100,300,60]}\n'"$chat_buttons" panel_chat_thread_verdict 3 1 "$a3"
verdict_is 1 "AC-7 (5.7): a cut newest answer is red" on_tree "$chat_tab$box_at"'{"id":"turn:3","value":"You can read about","frame":[0,300,300,60]}\n'"$chat_buttons" panel_chat_thread_verdict 3 1 "$a3"
verdict_is 1 "AC-7 (5.7): no New is red" on_tree "$chat_tab$box_at$newest_in"'{"id":"chat:older","title":"Older chats in HyperMe"}\n' panel_chat_thread_verdict 3 1 "$a3"
verdict_is 1 "AC-7 (5.7): no Older chats in HyperMe is red" on_tree "$chat_tab$box_at$newest_in"'{"id":"chat:new"}\n' panel_chat_thread_verdict 3 1 "$a3"
verdict_is 1 "AC-7 (5.7): no box frame proves nothing" on_tree "$chat_tab$newest_in$chat_buttons" panel_chat_thread_verdict 3 1 "$a3"

no_chats='{"role":"AXStaticText","value":"No chats yet"}\n'
verdict_is 0 "AC-7: an empty Chat says No chats yet, no turn, no New, no Older chats" on_tree "$chat_tab$no_chats" panel_chat_empty_verdict
verdict_is 1 "AC-7: an empty Chat without its line is red" on_tree "$chat_tab" panel_chat_empty_verdict
verdict_is 1 "AC-7: To do's empty line on Chat is red" on_tree "$chat_tab"'{"value":"Nothing to do"}\n' panel_chat_empty_verdict
verdict_is 1 "AC-7: a turn with the empty line is red" on_tree "$chat_tab$no_chats"'{"id":"turn:1:question"}\n' panel_chat_empty_verdict
verdict_is 1 "AC-7: New with no thread is red" on_tree "$chat_tab$no_chats"'{"id":"chat:new"}\n' panel_chat_empty_verdict
verdict_is 1 "AC-7: Older chats with no thread is red" on_tree "$chat_tab$no_chats"'{"id":"chat:older"}\n' panel_chat_empty_verdict
verdict_is 1 "AC-7: Chat not shown is red" on_tree "$todo_shown$no_chats" panel_chat_empty_verdict

link() { setup s5 > /dev/null && panel_link_verdict "$@"; }
verdict_is 0 "AC-7: a link click opens the link, copies nothing, keeps the panel" link "https://docs.example.com/leap-years" marker marker yes
verdict_is 1 "AC-7: a link click that opened nothing is red (chat_open_link not through the rig)" link "" marker marker yes
verdict_is 1 "AC-7: a link click that copied is red" link "https://docs.example.com/leap-years" "$a3" marker yes
verdict_is 1 "AC-7: a link click that closed the panel is red" link "https://docs.example.com/leap-years" marker marker no

stream() { setup s5 > /dev/null && printf '%b' "$1" > "$work/answers.jsonl" && printf '%b' "$2" > "$work/t.jsonl" && panel_stream_verdict "$work/t.jsonl" "$work/answers.jsonl" "A leap year has 366 days." "$3"; }
grown='"A "\n"A leap "\n"A leap year "\n"A leap year has 366 days."\n'
verdict_is 0 "AC-10: a typed question's answer streams on Chat and ends whole" stream "$grown" "$chat_tab" 1
verdict_is 1 "AC-10: the answer in one piece is red (it did not stream)" stream '"A leap year has 366 days."\n' "$chat_tab" 1
verdict_is 1 "AC-10: one partial answer only is red" stream '"A leap "\n"A leap year has 366 days."\n' "$chat_tab" 1
verdict_is 1 "AC-10: a partial that is not the start of the answer is red" stream '"A "\n"The leap "\n"A leap year "\n"A leap year has 366 days."\n' "$chat_tab" 1
verdict_is 1 "AC-10: an answer that never ended whole is red" stream '"A "\n"A leap "\n"A leap year "\n' "$chat_tab" 1
verdict_is 1 "AC-10: the panel left on To do is red" stream "$grown" "$todo_shown" 1
verdict_is 1 "AC-10: the stand-in model not asked is red" stream "$grown" "$chat_tab" 0
verdict_is 1 "AC-10: an unanswered rig is red" stream "$grown" "$chat_tab" ""

# answer_is <tree lines> <want>: panel_answer_to reads <want> for the streamed question.
answer_is() { [ "$(on_tree "$1" panel_answer_to "how many days are in a leap year")" = "$2" ]; }
earlier='{"id":"turn:3:question","value":"where can I read about leap years"}\n{"id":"turn:3","value":"You can read"}\n'
asked='{"id":"turn:pending:question","value":"how many days are in a leap year"}\n'
verdict_is 0 "AC-10: the answer read is the asked turn's" answer_is "$earlier$asked"'{"id":"turn:pending","value":"A leap "}\n' '"A leap "'
verdict_is 0 "AC-10: before the asked turn shows, no answer is read (not the thread's last)" answer_is "$earlier" ""
verdict_is 0 "AC-10: Thinking… is no answer" answer_is "$earlier$asked"'{"id":"turn:pending","value":"Thinking…"}\n' ""
verdict_is 1 "AC-10: the thread's earlier answer read as the asked one is red" answer_is "$earlier$asked" '"You can read"'
command_card() { setup s5 > /dev/null && panel_command_card_verdict "$@"; }
verdict_is 0 "AC-10: a typed command closes the panel, its card shows, the task is stored" command_card yes yes yes
verdict_is 1 "AC-10: the panel still open after a typed command is red" command_card no yes yes
verdict_is 1 "AC-10: no card after a typed command is red" command_card yes no yes
verdict_is 1 "AC-10: no task stored after a typed command is red" command_card yes yes no

box() { setup s5 > /dev/null && panel_box_dictation_verdict "$@"; }
verdict_is 0 "AC-10: the dictated words land at the box's caret; ↵ during Writing… asks nothing" box "Note: The meeting moved to Friday. end" "Note: " " end" "The meeting moved to Friday." 3 3
verdict_is 1 "AC-10: the words at the end, not at the caret, are red" box "Note:  endThe meeting moved to Friday." "Note: " " end" "The meeting moved to Friday." 3 3
verdict_is 1 "AC-10: the words replacing the box's text are red" box "The meeting moved to Friday." "Note: " " end" "The meeting moved to Friday." 3 3
verdict_is 1 "AC-10: ↵ during Writing… that asked Chat is red" box "Note: The meeting moved to Friday. end" "Note: " " end" "The meeting moved to Friday." 3 4
verdict_is 1 "AC-10: an unread store proves nothing" box "Note: The meeting moved to Friday. end" "Note: " " end" "The meeting moved to Friday." "" ""
microphone() { setup s5 > /dev/null && panel_microphone_verdict "$@"; }
verdict_is 0 "#1329: two clicks on the microphone leave the words in the box, unsent" microphone "The meeting moved to Friday." "The meeting moved to Friday." 1 0 3 3
verdict_is 1 "#1329: a box without the words is red" microphone "" "The meeting moved to Friday." 1 0 3 3
verdict_is 1 "#1329: a microphone not on while it listens is red" microphone "The meeting moved to Friday." "The meeting moved to Friday." 0 0 3 3
verdict_is 1 "#1329: a microphone still on after is red" microphone "The meeting moved to Friday." "The meeting moved to Friday." 1 1 3 3
verdict_is 1 "#1329: words sent by themselves are red" microphone "The meeting moved to Friday." "The meeting moved to Friday." 1 0 3 4
verdict_is 1 "#1329: an unread store proves nothing" microphone "The meeting moved to Friday." "The meeting moved to Friday." 1 0 "" ""
margin() { setup s5 > /dev/null && panel_margin_verdict "$@"; }
verdict_is 0 "#1329: a letter typed after a click left of the box's text goes before it" margin "xThe words." "xThe words." yes
verdict_is 1 "#1329: a letter that replaced the box's text is red" margin "x" "xThe words." yes
verdict_is 1 "#1329: a letter that went elsewhere is red" margin "The words." "xThe words." yes
verdict_is 1 "#1329: a box that lost its cursor is red" margin "xThe words." "xThe words." ""
letter() { setup s5 > /dev/null && panel_letter_verdict "$@"; }
verdict_is 0 "#1176: the letter after ↵ alone in the box, the question asked once" letter x x 1 2
verdict_is 1 "#1176: the sent question back in the box is red" letter "how many daysx" x 1 2
verdict_is 1 "#1176: the letter lost is red" letter "" x 1 2
verdict_is 1 "#1176: a question asked twice is red" letter x x 1 3
verdict_is 1 "#1176: an unread count proves nothing" letter x x "" ""
cancel() { setup s5 > /dev/null && panel_box_cancel_verdict "$@"; }
verdict_is 0 "AC-10: Esc while listening keeps the box's text and does no dictation" cancel "Keep this" "Keep this" "" 7 7 listening
verdict_is 1 "AC-10: words landed after Esc while listening are red" cancel "Keep this The meeting moved to Friday." "Keep this" "" 7 7 listening
verdict_is 1 "AC-10: the line still Listening… after Esc is red" cancel "Keep this" "Keep this" "Listening…" 7 7 listening
verdict_is 1 "AC-10: a dictation done after Esc is red" cancel "Keep this" "Keep this" "" 7 8 listening
verdict_is 1 "AC-10: words that land after Esc while writing are red" cancel "Keep this The meeting moved to Friday." "Keep this" "" 7 8 writing

# 7.6 (AC-7's Chat part): Chat's read failed, then Retry.
chat_failed='{"id":"note","role":"AXStaticText","value":"Couldn'"'"'t read your chats."}\n'
verdict_is 0 "AC-7: a failed read of Chat says so with Retry" on_tree "$chat_tab$chat_failed$retry" panel_chat_read_failed_verdict
verdict_is 1 "AC-7: Chat's failed read without Retry is red" on_tree "$chat_tab$chat_failed" panel_chat_read_failed_verdict
verdict_is 1 "AC-7: To do's red line on Chat is red" on_tree "$chat_tab$failed$retry" panel_chat_read_failed_verdict
verdict_is 1 "AC-7: Chat's red line on To do is red" on_tree "$todo_shown$chat_failed$retry" panel_chat_read_failed_verdict
back_turn='{"id":"turn:5","value":"'"$a3"'"}\n'
verdict_is 0 "AC-7: after Retry Chat's thread is back, the line and Retry gone" on_tree "$chat_tab$back_turn" panel_chat_read_back_verdict 5 "$a3"
verdict_is 1 "AC-7: Chat's red line still there after Retry is red" on_tree "$chat_tab$chat_failed$back_turn" panel_chat_read_back_verdict 5 "$a3"
verdict_is 1 "AC-7: Retry still on Chat after Retry is red" on_tree "$chat_tab$retry$back_turn" panel_chat_read_back_verdict 5 "$a3"
verdict_is 1 "AC-7: no thread back after Retry is red" on_tree "$chat_tab" panel_chat_read_back_verdict 5 "$a3"

wait_box() { setup s5 > /dev/null && panel_box_wait_verdict "$@"; }
verdict_is 0 "R-14a: ↵ during a dictation for the app asks nothing; after it, ↵ asks" wait_box 6 6 7 "" pasted
verdict_is 0 "R-14a: a dictation for the app with no app in front ends copied" wait_box 6 6 7 "" copied
verdict_is 1 "R-14a: ↵ during a dictation that asked Chat is red" wait_box 6 7 8 "" pasted
verdict_is 1 "R-14a: an idle ↵ that asked nothing proves nothing" wait_box 6 6 6 "" pasted
verdict_is 1 "R-14a: unread turns prove nothing" wait_box "" 6 7 "" pasted
verdict_is 1 "R-14a: a box that could not be read after the dictation is red" wait_box 6 6 7 "<unread>" pasted
verdict_is 1 "R-14a: the dictation's words in the box (not the app) are red" wait_box 6 6 7 "The meeting moved to Friday." pasted
verdict_is 1 "R-14a: a dictation that failed is red" wait_box 6 6 7 "" failed
verdict_is 1 "R-14a: an unread outcome is red" wait_box 6 6 7 "" ""

claim() { setup s5 > /dev/null && panel_box_claim_verdict "$@"; }
verdict_is 0 "#1107: the claim refused while closed; open, it restarts the quiet minutes and takes a dictation" claim '{"err":"the quick sheet is not open"}' yes "The meeting moved to Friday." "The meeting moved to Friday."
verdict_is 1 "#1107: a claim accepted while the panel is closed is red" claim '{"ok":null}' yes "The meeting moved to Friday." "The meeting moved to Friday."
verdict_is 1 "#1107: no answer to the closed claim is red" claim '' yes "The meeting moved to Friday." "The meeting moved to Friday."
verdict_is 1 "#1107: the panel closed two minutes after opening despite the claim is red" claim '{"err":"x"}' no "The meeting moved to Friday." "The meeting moved to Friday."
verdict_is 1 "#1107: a dictation that did not land in the box is red" claim '{"err":"x"}' yes "" "The meeting moved to Friday."

pop() { setup s5 > /dev/null && panel_pop_out_verdict "$@"; }
verdict_is 0 "AC-10a: ⌘↑ opens Home at Today, History and the thread, closing the panel each time" pop "#home yes|#history yes|#chat/4 yes|" 4
verdict_is 1 "AC-10a: ⌘↑ on Chat opening Chat's list, not the thread, is red" pop "#home yes|#history yes|#chat yes|" 4
verdict_is 1 "AC-10a: ⌘↑ on Dictations opening Today is red" pop "#home yes|#home yes|#chat/4 yes|" 4
verdict_is 1 "AC-10a: the panel still open after ⌘↑ is red" pop "#home no|#history yes|#chat/4 yes|" 4
verdict_is 1 "AC-10a: no thread in the store proves nothing" pop "#home yes|#history yes|#chat/ yes|" ""

pop_row() { setup s5 > /dev/null && panel_pop_out_row_verdict "$@"; }
verdict_is 0 "AC-10a, Q-8: ⌘↑ opens the selected task's place and History at the selected dictation, closing the panel" pop_row "#home yes|#history/7 yes|" 7
verdict_is 1 "AC-10a, Q-8: ⌘↑ on a selected dictation opening History's list, not the dictation, is red" pop_row "#home yes|#history yes|" 7
verdict_is 1 "AC-10a, Q-8: ⌘↑ on a selected dictation opening another dictation is red" pop_row "#home yes|#history/6 yes|" 7
verdict_is 1 "AC-10a, Q-8: ⌘↑ on a selected task opening elsewhere than Home's Today is red" pop_row "#chat yes|#history/7 yes|" 7
verdict_is 1 "AC-10a, Q-8: the panel still open after ⌘↑ on a selected row is red" pop_row "#home yes|#history/7 no|" 7
verdict_is 1 "AC-10a, Q-8: no dictation selected proves nothing" pop_row "#home yes|#history/ yes|" ""

waiting_mail() { setup s5 > /dev/null && panel_pop_out_waiting_mail_verdict "$@"; }
verdict_is 0 "AC-10a, Q-8: ⌘↑ on the waiting item opens its account's page, on the mail row Home's Today, closing the panel" waiting_mail "yes #home yes" "no #home yes"
verdict_is 1 "AC-10a, Q-8: ⌘↑ on the waiting item opening To do's page only (#home) is red" waiting_mail "no #home yes" "no #home yes"
verdict_is 1 "AC-10a, Q-8: ⌘↑ on the waiting item opening nothing is red" waiting_mail "no none yes" "no #home yes"
verdict_is 1 "AC-10a, Q-8: the panel still open after ⌘↑ on the waiting item is red" waiting_mail "yes #home no" "no #home yes"
verdict_is 1 "AC-10a, Q-8: the panel still open after ⌘↑ on the mail row is red" waiting_mail "yes #home yes" "no #home no"
verdict_is 1 "AC-10a, Q-8: ⌘↑ on the mail row opening elsewhere than Home's Today is red" waiting_mail "yes #home yes" "no #chat yes"
verdict_is 1 "AC-10a, Q-8: an unread waiting ⌘↑ proves nothing" waiting_mail "" "no #home yes"
verdict_is 1 "AC-10a, Q-8: an unread mail ⌘↑ proves nothing" waiting_mail "yes #home yes" ""
verdict_is 1 "AC-10a, Q-8: ⌘↑ on the mail row opening Settings is red" waiting_mail "yes #home yes" "yes #home yes"

# panel_select_sure with the ↓ keys stood in: the rig's answer to GET /rig/panel-selection, then
# the row wanted.
sure_of() {
  setup s5 > /dev/null
  local answer=$1
  panel_select() { :; }
  rig_get() { printf '%s' "$answer"; }
  panel_select_sure "$2"
}
verdict_is 0 "AC-10a, Q-8: the panel's selection is the row wanted before ⌘↑" sure_of '{"open":true,"selected":"waiting:connector:google:work"}' waiting:connector:google:work
verdict_is 1 "AC-10a, Q-8: another row selected is red" sure_of '{"open":true,"selected":"mail:14"}' waiting:connector:google:work
verdict_is 1 "AC-10a, Q-8: no row selected is red" sure_of '{"open":true,"selected":null}' mail:14
verdict_is 1 "AC-10a, Q-8: no panel showing is red" sure_of '{"open":false}' task:1
verdict_is 1 "AC-10a, Q-8: no answer from the rig is red" sure_of '' task:1

# panel_close_on_chat with the rig stood in: <Chat's tab event delivered> <the tab the tree shows>
# <the panel gone after the click on Hyper>.
close_chat_of() {
  setup s5 > /dev/null
  mkdir -p "$work/panel"
  rm -f "$work/clicked"
  local delivered=$1 shown=$2 gone=$3
  panel_event() { [ "$delivered" = yes ]; }
  panel_read() {
    if [ "$gone" = yes ] && [ -e "$work/clicked" ]; then return 1; fi
    printf '{"id":"%s","value":1}\n' "$shown" > "$work/panel/tree.jsonl"
  }
  rig_post() { touch "$work/clicked"; }
  panel_close_on_chat
}
verdict_is 0 "AC-7 (5.7): Chat shown, then closed by the click on Hyper" close_chat_of yes tab:chat yes
verdict_is 1 "AC-7 (5.7): Chat's tab event that reached no panel is red" close_chat_of no tab:chat yes
verdict_is 1 "AC-7 (5.7): a panel not on Chat after its tab event is red" close_chat_of yes tab:todo yes
verdict_is 1 "AC-7 (5.7): a panel still open after the click on Hyper is red" close_chat_of yes tab:chat no

# panel_opening_tab with the rig stood in: <the panel open before>; 0 when it did right: open, no
# click and `still open`; closed, the click and the tab it opened on.
opening_of() {
  setup s5 > /dev/null
  mkdir -p "$work/panel"
  rm -f "$work/clicked"
  local open=$1 said rc=0
  panel_read() {
    if [ "$open" != yes ] && [ ! -e "$work/clicked" ]; then return 1; fi
    printf '{"id":"tab:chat","value":1}\n' > "$work/panel/tree.jsonl"
  }
  rig_post() { touch "$work/clicked"; }
  said=$(panel_opening_tab "opening-$open") || rc=1
  if [ "$open" = yes ]; then
    [ "$rc" = 1 ] && [ "$said" = "still open" ] && [ ! -e "$work/clicked" ]
  else
    [ "$rc" = 0 ] && [ "$said" = tab:chat ] && [ -e "$work/clicked" ]
  fi
}
verdict_is 0 "AC-7 (5.7): with the panel still open the opening clicks nothing and says so" opening_of yes
verdict_is 0 "AC-7 (5.7): with the panel closed the opening clicks Hyper and reads its tab" opening_of no

opening() { setup s5 > /dev/null && panel_opening_tab_verdict "$@"; }
verdict_is 0 "AC-7 (5.7): Chat with the ring off, To do with the ring on, To do at a new day" opening false tab:chat true tab:todo false tab:todo
verdict_is 1 "AC-7 (5.7): To do with the ring off and Chat the last tab is red (opening_tab, last_closed)" opening false tab:todo true tab:todo false tab:todo
verdict_is 1 "AC-7 (5.7): Chat with the ring on is red (the ring not read on opening)" opening false tab:chat true tab:chat false tab:todo
verdict_is 1 "AC-7 (5.7): Chat at the first opening of a new day is red (the day not compared)" opening false tab:chat true tab:todo false tab:chat
verdict_is 1 "AC-7 (5.7): a ring on before the Chat opening proves nothing" opening true tab:chat true tab:todo false tab:todo
verdict_is 1 "AC-7 (5.7): a typed task that lit no ring proves nothing" opening false tab:chat false tab:todo false tab:todo
verdict_is 1 "AC-7 (5.7): a ring on at the new day proves nothing" opening false tab:chat true tab:todo true tab:todo
verdict_is 1 "AC-7 (5.7): no panel at an opening is red" opening false none true tab:todo false tab:todo

idle() { setup s5 > /dev/null && panel_idle_verdict "$@"; }
verdict_is 0 "AC-10a: alone it closes after its quiet time; the pointer over it holds it; it closes once the pointer leaves" idle yes yes yes yes
verdict_is 1 "AC-10a: a panel gone before its quiet time is red" idle no yes yes yes
verdict_is 1 "AC-10a: a panel still open after its quiet time is red" idle yes no yes yes
verdict_is 1 "AC-10a: a panel that closed with the pointer over it is red" idle yes yes no yes
verdict_is 1 "AC-10a: a panel still open well after the pointer left is red" idle yes yes yes no

# idle_ms_is <start> <ms>: the quiet time scripts/rig-e2e.sh hands that start's app.
idle_ms_is() { setup s5 > /dev/null && [ "$(sheet_idle_ms_of "$1")" = "$2" ]; }
verdict_is 0 "AC-10a: the idle start's app gets a quiet time of PANEL_IDLE_S" idle_ms_is idle 10000
# #1142, AC-7: panel_wake_read_verdict <last read before> <after> <real ms when read> <real minute>.
verdict_is 0 "#1142: a read of To do after the wall clock passed its minute is ok" bash -c "tap=/dev/null; . '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_wake_read_verdict 1000 64000 30000 60000"
verdict_is 1 "#1142: no newer read after the wall clock passed the minute is red" bash -c "tap=/dev/null; . '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_wake_read_verdict 1000 1000 30000 60000"
verdict_is 1 "#1142: unread reads are red" bash -c "tap=/dev/null; . '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_wake_read_verdict '' 64000 30000 60000"
verdict_is 1 "#1142: the real minute coming first proves nothing" bash -c "tap=/dev/null; . '$root/scripts/rig-e2e-lib.sh' 2> /dev/null; panel_wake_read_verdict 1000 64000 60500 60000"

verdict_is 0 "AC-10a: every other start keeps two minutes (no override)" idle_ms_is chat ""
verdict_is 0 "AC-10a: the cards start keeps two minutes, its panel open about a minute" idle_ms_is cards ""

holds() { setup s5 > /dev/null && panel_holds_verdict "$@"; }
verdict_is 0 "AC-10a: a nudge while the panel is open is held, rings, and rises after" holds yes true none card yes
verdict_is 1 "AC-10a: a card shown over the open panel is red" holds yes true card card yes
verdict_is 1 "AC-10a: the mark not lit while held is red" holds yes false none card yes
verdict_is 1 "AC-10a: no card after the panel closed is red" holds yes true none none yes
verdict_is 1 "AC-10a: a card without the task's words is red" holds yes true none card no
verdict_is 1 "AC-10a: the panel not open when the nudge came proves nothing" holds no true none card yes

# Spec 1291 slice 1a: the rig's clock and its failing task store.
rig_clock() { setup s5 > /dev/null && rig_clock_verdict "$@"; }
verdict_is 0 "1291: a clock moved past a nudge raises its card" rig_clock yes no yes 100 300
verdict_is 1 "1291: a clock that did not move is red" rig_clock no no yes 100 300
verdict_is 1 "1291: a card before the move is red" rig_clock yes yes yes 100 300
verdict_is 1 "1291: no card after the move is red" rig_clock yes no no 100 300
verdict_is 1 "1291: the nudge's real time come proves nothing" rig_clock yes no yes 300 300
rig_store() { setup s5 > /dev/null && rig_store_verdict "$@"; }
verdict_is 0 "1291: a failing store refuses both and comes back" rig_store failed failed no yes
verdict_is 1 "1291: a read that works while it fails is red" rig_store worked failed no yes
verdict_is 1 "1291: a write that works while it fails is red" rig_store failed worked no yes
verdict_is 1 "1291: a refused task in the store is red" rig_store failed failed yes yes
verdict_is 1 "1291: a store that stays broken is red" rig_store failed failed no no
# Spec 1291 slice 1b: what each moment of a to-do showed.
alerts_were() { setup s5 > /dev/null && alert_verdict "$@"; }
verdict_is 0 "1291: a card with its words, then nothing" alerts_were ahead "in 10 min" "Pay · in 10 min" later nothing nothing
verdict_is 1 "1291: no card where one is due is red" alerts_were ahead "in 10 min" nothing
verdict_is 1 "1291: a card without the words is red" alerts_were ahead "in 10 min" "Pay · now"
verdict_is 1 "1291: a card again after an answer is red" alerts_were ahead "in 10 min" "Pay · in 10 min" later nothing "Pay · now"
verdict_is 1 "1291: a clock that did not move does not pass for nothing" alerts_were later nothing "the clock did not move"

# Spec 1291 slice 2c-ii: what the checks read in an alert's words, and the order on the morning card.
reads_as() { # <want> <helper> <args…>: what that helper of the lib says
  local want=$1
  shift
  [ "$(setup s5 > /dev/null && "$@")" = "$want" ]
}
verdict_is 0 "1291: an alert with no keys says so" reads_as yes says "Pay rent Back now Click to confirm" "Click to confirm"
verdict_is 0 "1291: an alert with its keys does not" reads_as no says "Pay rent Back now" "Click to confirm"
verdict_is 0 "1291: no alert is neither" reads_as "no card" says nothing "Click to confirm"
verdict_is 0 "1291: a clock that did not move is neither" reads_as "no card" says "the clock did not move" "Click to confirm"
verdict_is 0 "1291: a to-do named twice is counted twice" reads_as 2 times_in "Ring Ana, Ring Ana, Pay rent" "Ring Ana"
verdict_is 0 "1291: a to-do not named is counted none" reads_as 0 times_in nothing "Ring Ana"
verdict_is 0 "1291: the missed one first on the card" reads_as yes listed_before "Good morning Water palm Tidy shelf" "Water palm" "Tidy shelf"
verdict_is 0 "1291: the missed one second on the card" reads_as no listed_before "Good morning Tidy shelf Water palm" "Water palm" "Tidy shelf"
verdict_is 0 "1291: the missed one not on the card" reads_as no listed_before "Good morning Tidy shelf" "Water palm" "Tidy shelf"

# Spec 1291 slice 3b: what each list holds, and when each to-do comes back.
lists_were() { setup s5 > /dev/null && state_verdict "$@"; }
verdict_is 0 "1291: lists as wanted" lists_were today "a|b" "a|b" later "" ""
verdict_is 1 "1291: a to-do in neither list is red" lists_were today "a|b" "a" later "" ""
verdict_is 1 "1291: a list that was not read is red" lists_were today "a|b" ""
comes_back() { setup s5 > /dev/null && TZ=UTC remind_verdict "$@"; }
# Asked on Thursday 26 November 2026 at 14:00 UTC.
verdict_is 0 "1291: an hour, tomorrow, Monday and a date are the times wanted" comes_back \
  hour +3600 1795701600 1795705210 next "tomorrow 09:00" 1795701600 1795770000 \
  week "monday 09:00" 1795701600 1796029200 date "2026-12-08 09:00" 1795701600 1796720400
verdict_is 1 "1291: an hour that is two is red" comes_back hour +3600 1795701600 1795708800
verdict_is 1 "1291: Monday at another hour is red" comes_back week "monday 09:00" 1795701600 1796032800
verdict_is 1 "1291: the Monday after is red" comes_back week "monday 09:00" 1795701600 1796634000
verdict_is 1 "1291: a to-do not put off is red" comes_back hour +3600 1795701600 none

# Spec 1291 slice 7: the menu's pause, a row of Settings, and an event moved in the stand-in.
menu_pause() { # <the menu opens> <it has the item>
  setup s5 > /dev/null
  tray_open() { "$opens" || { echo "no menu"; return 1; }; }
  tray_choose() { "$has"; }
  tray_opened() { false; }
  local opens=$1 has=$2 why
  why=$(hyper_menu pause "Pause alerts for 1 hour") && [ -z "$why" ]
}
one_workday() { # <a line of the config>
  setup oneworkday > /dev/null
  printf '%s\n' '[tasks]' "$1" 'stale_after = 3' > "$work/config.toml"
  no_morning_card "$work/config.toml" sun \
    && [ "$(tr '\n' ' ' < "$work/config.toml")" = '[tasks] workdays = ["sun"] stale_after = 3 ' ]
}
verdict_is 0 "1291: the pause's start has one workday" one_workday 'workdays = ["mon", "tue"]'
verdict_is 1 "1291: a config with no workdays is red" one_workday '# workdays = ["mon"]'
verdict_is 0 "1291: the menu's item pressed says nothing" menu_pause true true
verdict_is 1 "1291: a menu without the item is red" menu_pause true false
verdict_is 1 "1291: a menu that does not open is red" menu_pause false true
row_saved() { setup s5 > /dev/null && answer() { echo "$said"; } && local said=$1 && [ -z "$(set_alerts todos 30)" ]; }
verdict_is 0 "1291: a saved row says nothing" row_saved '{"ok":null}'
verdict_is 1 "1291: a row that was not saved is red" row_saved '{"err":"no"}'
verdict_is 1 "1291: a row with no answer is red" row_saved '{"pending":true}'
# Spec 1291 slice 8: the scripted call.
call_said() { setup s5 > /dev/null && rig_post() { echo "$said"; } && local said=$1 && shift && "$@"; }
verdict_is 0 "1291: a call the rig started" call_said '{"call":"com.example.Talk","seconds":40}' call_on 40
verdict_is 1 "1291: a call the rig refused is red" call_said '{"error":"no"}' call_on 40
verdict_is 1 "1291: a call with no answer is red" call_said '' call_on 40
verdict_is 0 "1291: a call the rig ended" call_said '{"call":"com.example.Talk","ended":true}' call_off
verdict_is 1 "1291: the end of no call is red" call_said '{"call":"com.example.Talk"}' call_off
verdict_is 0 "1291: a meeting the rig recorded" call_said '{"meeting":"0"}' meeting_on 0
verdict_is 0 "1291: a meeting the rig ended" call_said '{"meeting":"off"}' meeting_on off
verdict_is 1 "1291: a meeting the rig refused is red" call_said '{"error":"no"}' meeting_on 0
event_moved() { setup s5 > /dev/null && rig_post() { echo "$said"; } && local said=$1 && event_at event-own 1795701600; }
verdict_is 0 "1291: an event moved in the one account" event_moved '{"event":"event-own","accounts":1}'
verdict_is 1 "1291: an event no account has is red" event_moved '{"event":"event-own","accounts":0}'
verdict_is 1 "1291: a rig that does not answer is red" event_moved ""

# Spec 1291 slice 5: a to-do said by voice counts only once it is there with a reminder.
is_set() { # <remind_at's answer>
  setup s5 > /dev/null
  local answer=$1
  remind_at() { printf '%s' "$answer"; }
  remind_set "Ring Ana"
}
verdict_is 0 "1291: a to-do with a reminder is put off by voice" is_set 1795770000
verdict_is 1 "1291: a to-do with no reminder is not" is_set none
verdict_is 1 "1291: a to-do not on the list is not" is_set ""

parked() { setup s5 > /dev/null && panel_parked_verdict "$@"; }
verdict_is 0 "AC-10a: the Draft parked by the click comes back when the panel closes" parked yes yes yes yes
verdict_is 1 "AC-10a: a Draft not parked by the click is red" parked no yes yes yes
verdict_is 1 "AC-10a: no panel over the Draft is red" parked yes no yes yes
verdict_is 1 "AC-10a: a Draft that did not come back is red" parked yes yes no yes
verdict_is 1 "AC-10a: a Draft still parked after it came back is red" parked yes yes yes no

# AC-8: the thread's words in the stand-in model's requests, on any port, and the Google
# connector's calls that are not reads; an unanswered rig or no record is never 0.
said_of() { (setup s3 > /dev/null && said_body=$1 && rig_get() { printf '%s' "$said_body"; } && thread_said) || echo none; }
got="$(said_of '{"40001":{"rig-cleanup":["{\"m\":\"Hi, are you free for lunch on Thursday at one?\"}","x"]},"40002":{"rig-chat":["free for lunch on Thursday"]}}') $(said_of '{"40001":{"rig":["call the bank"]}}') $(said_of '')"
if [ "$got" = "2 0 none" ]; then
  pass "AC-8: the thread's words are counted on every port, and an unanswered rig is not 0"
else
  fail "AC-8: the thread's words are counted on every port, and an unanswered rig is not 0 (got $got)"
fi
writes_of() {
  (
    setup s3 > /dev/null
    printf '%b' "$1" > "$work/data/google-calls.jsonl"
    [ -n "$1" ] || rm "$work/data/google-calls.jsonl"
    google_writes || echo none
  )
}
reads='{"rpc":"tools/call","tool":"search_threads"}\n{"rpc":"tools/call","tool":"get_thread"}\n{"rpc":"tools/call","tool":"list_events"}\n{"rpc":"initialize"}\n'
got="$(writes_of "$reads") $(writes_of "$reads"'{"rpc":"tools/call","tool":"create_draft"}\n{"rpc":"tools/call","tool":"modify_thread"}\n') $(writes_of '')"
if [ "$got" = "0 2 none" ]; then
  pass "AC-8: the Google connector's calls that are not reads are counted, and no record is not 0"
else
  fail "AC-8: the Google connector's calls that are not reads are counted, and no record is not 0 (got $got)"
fi

# Spec 1049, slice 1: the awaiting list (rig/awaiting-checks.txt) in the end to end verdict. A
# made-up list and report: the run lists two tests, `one` and `two`, and `two` awaits a slice.
verdict_case() { # <want 0|1> <case> <awaiting list> <report lines>
  local want=$1 name=$2 got=0
  (
    setup awaiting > /dev/null
    AWAITING="$work/awaiting.txt"
    printf '%b' "$3" > "$AWAITING"
    printf '%b' "$4" > "$tap"
    tests="one two" e2e_verdict
  ) > "$scratch/verdict.out" 2>&1 || got=1
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (said: $(tr '\n' ' ' < "$scratch/verdict.out"))"; fi
}
list='# a comment\n\ne2e::two 1049/3\nlive::other 1049/6\n'
verdict_case 0 "an awaiting test that reports not ok once is not red" "$list" 'ok one\nnot ok two\n#   why two\n'
verdict_case 1 "an awaiting test that reports ok is red: its slice takes it off the list" "$list" 'ok one\nok two\n'
verdict_case 1 "an awaiting test that did not report is red" "$list" 'ok one\n'
verdict_case 1 "an awaiting test whose only not ok is the tally's is red" "$list" 'ok one\nnot ok two\n#   reported 0 times, not once\n'
verdict_case 1 "an awaiting test reported twice is red" "$list" 'ok one\nnot ok two\nnot ok two\n'
verdict_case 1 "a test not on the list that reports not ok is still red" "$list" 'not ok one\nnot ok two\n'
verdict_case 1 "a name on the list that is no test is red" 'e2e::three 1049/3\n' 'ok one\nok two\n'
verdict_case 1 "a line of the list that does not read is red" 'e2e::two\n' 'ok one\nnot ok two\n'
verdict_case 0 "with nothing awaiting, every test ok once is green" '# none\n' 'ok one\nok two\n'
unreadable() { (setup awaiting > /dev/null && AWAITING="$work/none.txt" && printf 'ok one\n' > "$tap" && tests=one e2e_verdict) > /dev/null 2>&1; }
if unreadable; then fail "an awaiting list that cannot be read is red"; else pass "an awaiting list that cannot be read is red"; fi
# The repository's own list: it reads, and each e2e name on it is a listed test (the live ones are
# scripts/test-rig-live.sh's).
real_list() {
  (setup awaiting > /dev/null && names=$(awaiting_names e2e) && for t in $names; do
    case " $tests " in *" $t "*) ;; *) echo "$t is not a listed test"; exit 1 ;; esac
  done) > "$scratch/names.out" 2>&1
}
if real_list; then
  pass "rig/awaiting-checks.txt reads, and its e2e names are listed tests"
else
  fail "rig/awaiting-checks.txt reads, and its e2e names are listed tests ($(tr '\n' ' ' < "$scratch/names.out"))"
fi

# Issue 1496: the run in five parts, one hosted Mac each. halves_of <list> <case body>: that list's
# parts with those cases in front of the starts' own table, or `refused`.
halves_of() {
  (
    setup halves > /dev/null
    eval "made_up() { case \"\$1\" in $2 *) return 1 ;; esac; }"
    eval "real_$(declare -f start_of)"
    start_of() { made_up "$1" || real_start_of "$1"; }
    for h in $halves; do tests=${1:-$tests} tests_of "$h" 2> /dev/null || echo refused; done
  )
}
listed=$(setup list > /dev/null && echo "$tests")
both=$(halves_of "" "")
if [ "$(echo "$both" | grep -c .)" = 5 ] \
  && [ "$(echo "$both" | tr ' ' '\n' | sort)" = "$(echo "$listed" | tr ' ' '\n' | sort -u)" ]; then
  pass "1496 AC-1: every listed test is in exactly one half"
else
  fail "1496 AC-1: every listed test is in exactly one half (in none, or in both: $(printf '%s\n%s\n' "$both" "$listed" | tr ' ' '\n' | sort | uniq -c | awk '$1 != 2 { print $2 }' | tr '\n' ' '))"
fi
if [ "$(halves_of "a_new_test home_opens_once" 'a_new_test) echo brand-new ;;' | sort -u)" = refused ]; then
  pass "1496 AC-1: a new start that is in no half is red"
else
  fail "1496 AC-1: a new start that is in no half is red"
fi
if (setup halves > /dev/null; tests_of 6 || tests_of "") > /dev/null 2>&1; then
  fail "1496 AC-1: a half that does not exist lists no test"
else
  pass "1496 AC-1: a half that does not exist lists no test"
fi
# A test with no start of its own runs in the start before it, so it goes where that start goes.
got=$(halves_of "home_opens_once first_loose meeting_needs_a_yes second_loose panel_holds_cards third_loose deep_draft_off_shows_nothing fourth_loose agent_door_closed fifth_loose" 'first_loose | second_loose | third_loose | fourth_loose | fifth_loose) echo "" ;;' | command paste -sd '|' -)
if [ "$got" = "home_opens_once first_loose|meeting_needs_a_yes second_loose|panel_holds_cards third_loose|deep_draft_off_shows_nothing fourth_loose|agent_door_closed fifth_loose" ]; then
  pass "1496 AC-2: a test with no start of its own stays with the start before it"
else
  fail "1496 AC-2: a test with no start of its own stays with the start before it (got: $got)"
fi
# The line scripts/rig-e2e.sh writes in a half's report, which the ledger reads (rig-ledger.sh).
# shellcheck disable=SC2016 # the line of the script, as it is written there
if [ "$(setup part > /dev/null; part_line 1)" = "# part 1 of 5" ] \
  && grep -qxF 'if [ $# -eq 3 ]; then part_line "$3" >> "$tap"; fi' "$root/scripts/rig-e2e.sh"; then
  pass "1496 AC-3: a half's report says which part of the run it is"
else
  fail "1496 AC-3: a half's report says which part of the run it is"
fi
# What the end of a whole run checks of every start, each half checks of its own.
ends=$(echo "$both" | grep -oE '[a-z_]*saw_nothing_forbidden' | command paste -sd ' ' -)
if [ "$ends" = "the_first_half_saw_nothing_forbidden the_google_stand_in_saw_nothing_forbidden the_alerts_part_saw_nothing_forbidden the_deep_part_saw_nothing_forbidden the_agent_part_saw_nothing_forbidden" ] \
  && [[ $(echo "$both" | head -1) == *" the_first_half_saw_nothing_forbidden" ]] \
  && [[ $(echo "$both" | tail -1) == *" the_agent_part_saw_nothing_forbidden" ]]; then
  pass "1496 AC-2: each half ends with its own check of the record, the Keychain and the packets"
else
  fail "1496 AC-2: each half ends with its own check of the record, the Keychain and the packets (got: $ends)"
fi
# A half's report is judged by its own tests: the other half's missing is not its fault, nor is an
# awaiting test of the other half; a test that is not its own is.
half_verdict() { # <awaiting list> <lines after half 2's own>
  (
    setup half > /dev/null
    AWAITING="$work/awaiting.txt"
    printf '%b' "$1" > "$AWAITING"
    own=$(tests_of 2)
    { for t in $own; do echo "ok $t"; done; printf '%b' "$2"; } > "$tap"
    tests=$own e2e_verdict
  )
}
if half_verdict 'e2e::home_opens_once 1/1\n' '' > /dev/null; then
  pass "1496 AC-1: a half is green on its own tests, though a test of the other half awaits a slice"
else
  fail "1496 AC-1: a half is green on its own tests, though a test of the other half awaits a slice"
fi
if ! said=$(half_verdict '' 'ok home_opens_once\n') && [ "$said" = "home_opens_once reported, but it is not a test of this run" ]; then
  pass "1496 AC-1: a half that ran a test of the other half is red"
else
  fail "1496 AC-1: a half that ran a test of the other half is red"
fi

# Spec 975, AC-32: the end-of-run check on the stand-in's record, the Keychain count and the
# capture. Each case is a record and a capture; only the last is green.
calls='{"rpc":"tools/call","tool":"list_events","forbidden":false}'
forbidden='{"rpc":"tools/call","tool":"send_message","forbidden":true}'
curl_out='12:00:00.000000 (en0, proc curl:4001, svc BE, out) IP 10.0.0.2.50000 > 140.82.121.4.443'
app_lo='12:00:01.000000 (lo0, proc hyperme:4242, svc BE, out) IP 127.0.0.1.50001 > 127.0.0.1.50002'
app_out='12:00:02.000000 (en0, proc hyperme:4242, svc BE, out) IP 10.0.0.2.50003 > 142.250.0.1.443'
helper_out='12:00:03.000000 (en0, proc com.apple.WebKit.Networking:4300, eproc hyperme:4242, svc BE, out) IP 10.0.0.2.50004 > 142.250.0.1.443'
lost_none='tcpdump: data link type PKTAP\n97539 packets captured\n97611 packets received by filter\n0 packets dropped by kernel\n'
nothing_forbidden() { # record, packets, keychain calls, [tcpdump's last words] -> the test's line
  (
    setup forbidden > /dev/null
    pid=4242
    printf '%s\n' "$1" | grep . > "$work/data/google-calls.jsonl"
    printf '%s\n' "$2" | grep . > "$work/packets.txt"
    printf '%b' "${4-$lost_none}" > "$work/tcpdump.err"
    capture_pid=1
    capture_stop() { capture_pid=""; }
    keychain=$3
    curl() { echo "$keychain"; }
    the_google_stand_in_saw_nothing_forbidden > /dev/null 2>&1
    grep -E '^(not )?ok the_google_stand_in_saw_nothing_forbidden$' "$tap" | cut -c1-2
  )
}
got="$(nothing_forbidden "" "$curl_out" 0)"
got="$got $(nothing_forbidden "$calls
$forbidden" "$curl_out" 0)"
got="$got $(nothing_forbidden "$calls" "$curl_out" 1)"
got="$got $(nothing_forbidden "$calls" "" 0)"
got="$got $(nothing_forbidden "$calls" "$app_lo" 0)"
got="$got $(nothing_forbidden "$calls" "$curl_out
$app_out" 0)"
got="$got $(nothing_forbidden "$calls" "$curl_out
$helper_out" 0)"
got="$got $(nothing_forbidden "$calls" "$curl_out
$app_lo" 0)"
other_out='12:00:04.000000 (en0, proc AssetCacheLocato:3815, svc BE, in) IP 17.0.0.1.443 > 10.0.0.2.50005'
# A large capture, under rig-e2e.sh's pipefail: the curl line first, many after it.
big="$curl_out
$(for _ in $(seq 1 20000); do echo "$other_out"; done)"
got="$got $(set -o pipefail; nothing_forbidden "$calls" "$big" 0)"
if [ "$got" = "no no no no no no no ok ok" ]; then
  pass "the Google run is red on an empty record, a forbidden call, a Keychain call, a capture that saw nothing beyond loopback, or a packet of the app or its helper beyond it"
else
  fail "the Google run's end check (empty record, forbidden, keychain, empty capture, loopback only, app out, helper out, clean, clean and large under pipefail: $got, not no no no no no no no ok ok)"
fi
# Issue 1600: a capture that lost a packet, or did not say how many, cannot vouch for the app.
got="$(nothing_forbidden "$calls" "$curl_out" 0 "$lost_none")"
got="$got $(nothing_forbidden "$calls" "$curl_out" 0 '97539 packets captured\n72 packets dropped by kernel\n')"
got="$got $(nothing_forbidden "$calls" "$curl_out" 0 '97539 packets captured\n1 packet dropped by kernel\n')"
got="$got $(nothing_forbidden "$calls" "$curl_out" 0 '10 packets dropped by kernel\n')"
got="$got $(nothing_forbidden "$calls" "$curl_out" 0 'tcpdump: data link type PKTAP\n')"
got="$got $(nothing_forbidden "$calls" "$curl_out" 0 '')"
got="$got $(nothing_forbidden "$calls" "$curl_out" 0 "${lost_none}tcpdump: truncated dump file; tried to read 32 captured bytes, only got 8\n")"
if [ "$got" = "ok no no no no no no" ]; then
  pass "1600 AC-1, AC-3: the end check is red when the capture lost a packet, gave no count or was cut short"
else
  fail "1600 AC-1, AC-3: the end check is red when the capture lost a packet, gave no count or was cut short (none, 72, 1, 10, no count, nothing, cut short: $got, not ok no no no no no no)"
fi
# AC-2: the packets go to a file as they are and become text at the end; the file itself is not kept.
# sudo and tcpdump are stand-ins: nothing is captured here.
# shellcheck disable=SC2016,SC2033 # the stand-ins' own words; the real kill
capture_with() { # <what tcpdump says when it is stopped> <what reading the file says> [its exit] -> what the capture lacks
  (
    setup "capture-$RANDOM" > /dev/null
    mkdir -p "$work/fakes"
    printf '#!/bin/bash\nshift\n[ "$1" = /usr/sbin/sysctl ] || exec "$@"\n' > "$work/fakes/sudo"
    cat > "$work/fakes/tcpdump" << FAKE
#!/bin/bash
echo "\$*" >> "$work/tcpdump.args"
case " \$* " in
  *" -r "*) printf '%s\n' '$curl_out'; printf 'reading from PCAP-NG file\n$2' >&2; exit ${3:-0} ;;
  *) trap 'printf "$1" >&2; exit 0' INT TERM; echo raw; while :; do /bin/sleep 0.1; done ;;
esac
FAKE
    chmod +x "$work/fakes/sudo" "$work/fakes/tcpdump"
    PATH="$work/fakes:$PATH"
    unset -f sleep
    rig_capture_start "$work" en0 || { echo "did not start: $(cat "$work/tcpdump.err")"; exit; }
    [ -s "$work/packets.txt" ] && echo "text while it runs;"
    sudo -n kill -TERM "$rig_capture_pid"
    rig_capture_stop
    [ "$(cat "$work/packets.txt")" = "$curl_out" ] || echo "no text at the end;"
    [ ! -e "$work/packets.pcapng" ] || echo "the packets are kept;"
    grep -q -- '-i pktap,en0 .*-w -' "$work/tcpdump.args" || echo "not to a file: $(cat "$work/tcpdump.args");"
    rig_capture_lost "$work"
  )
}
got="$(capture_with '0 packets dropped by kernel\n' '')|$(capture_with '7 packets dropped by kernel\n' '')|$(capture_with '0 packets dropped by kernel\n' 'tcpdump: truncated dump file\n')|$(capture_with '0 packets dropped by kernel\n' 'tcpdump: unknown file format\n' 1)|$(capture_with '' '' | cut -c1-49)"
want="|the capture lost 7 packets, and any of them could be the app's|the capture was cut short: tcpdump: truncated dump file|the capture was cut short: error: the packets could not all be read|the capture did not say how many packets it lost:"
if [ "$got" = "$want" ]; then
  pass "1600 AC-2: the packets are saved as they come, read as text at the end, and not kept"
else
  fail "1600 AC-2: the packets are saved as they come, read as text at the end, and not kept (got: $got)"
fi
# AC-4: both scripts capture through the one file, and neither starts tcpdump by itself.
if [ "$(grep -lE '^[^#]*tcpdump -' "$root"/scripts/*.sh | sed 's|.*/||' | grep -v '^test-' | tr '\n' ' ')" = "rig-capture.sh " ] \
  && [ "$(grep -lE '^[^#]*rig_capture_lost ' "$root"/scripts/rig-e2e-lib.sh "$root"/scripts/rig-app-start.sh | grep -c .)" = 2 ]; then
  pass "1600 AC-4: the app start check follows the same rule, through the same capture"
else
  fail "1600 AC-4: the app start check follows the same rule, through the same capture"
fi
# Issue 1496, AC-2: the first half's end check reads the same, and the tools the app started, which
# the whole run reads in the_apps_tools_are_the_systems, a test of the second half.
first_half_end() { # packets, tools that ran -> the test's line
  (
    setup first-half > /dev/null
    pid=4242
    echo "$calls" > "$work/data/google-calls.jsonl"
    printf '%s\n' "$1" > "$work/packets.txt"
    printf '%b' "$lost_none" > "$work/tcpdump.err"
    printf '%s' "$2" > "$work/other-tools.txt"
    capture_pid=1
    capture_stop() { capture_pid=""; }
    curl() { echo 0; }
    the_first_half_saw_nothing_forbidden > /dev/null 2>&1
    grep -E '^(not )?ok the_first_half_saw_nothing_forbidden$' "$tap" | cut -c1-2
  )
}
got="$(first_half_end "$curl_out" "") $(first_half_end "$curl_out
$app_out" "") $(first_half_end "$curl_out" "sysctl
")"
if [ "$got" = "ok no no" ]; then
  pass "1496 AC-2: the first half's end check is red on a packet beyond loopback, or a tool that is not the system's"
else
  fail "1496 AC-2: the first half's end check is red on a packet beyond loopback, or a tool that is not the system's ($got, not ok no no)"
fi

# Spec 975, AC-18 to AC-22: a switch test is ok only when its line shows beside the tool with the
# tool switched, the top of the page says so (#1362), both go with it back on Read, and its own
# check passes.
switch_with() { # line shown (yes/no), line gone after (yes/no), check's output, page unread (yes/no), top right (yes), always "Works" (works) or never again (late) -> the line
  (
    setup "switch-$1-$2" > /dev/null
    shown=$1 goes=$2 said=$3 unread=${4:-no} top=${5:-yes}
    open_account() { true; }
    set_tool() { echo "$2" > "$work/access"; }
    is_read() { [ "$(cat "$work/access")" = read ]; }
    page_has() { if is_read; then [ "$goes" = no ]; else [ "$shown" = yes ]; fi; }
    tool_says() { if page_has; then echo "Mail is not updating while this is Off."; fi; }
    account_state() { if [ "$top" = works ] || { is_read && [ "$top" != late ]; }; then echo "Works · not synced yet"; else echo "Mail is not updating"; fi; }
    tool_select() { [ "$unread" != yes ]; }
    a_check() { printf '%s' "$said"; }
    gone_home() { :; }
    switched mail_tool_off_shows_its_line search_threads off "Mail is not updating" "Mail is not updating while this is Off." a_check > /dev/null 2>&1
    grep -E '^(not )?ok mail_tool_off_shows_its_line$' "$tap" | cut -c1-2
  )
}
got="$(switch_with yes yes "") $(switch_with no yes "") $(switch_with yes no "") $(switch_with yes yes "no list_events call") $(switch_with yes yes "" yes) $(switch_with yes yes "" no works) $(switch_with yes yes "" no late)"
if [ "$got" = "ok no no no no no no" ]; then
  pass "a switch test needs its line beside the tool, the top saying so, both gone on a page it can read, and its own check"
else
  fail "a switch test needs its line beside the tool, the top saying so, both gone on a page it can read, and its own check (all, not shown, not gone, check failed, page unread, top still Works, top never Works again: $got, not ok no no no no no no)"
fi


# Spec 975, AC-18 and AC-22: a Review that failed (a server id that is none) is red, even when the
# other Review's call is in the record (the first hosted run passed M-2 on that).
reviewed_with() { # first answer, second answer -> what reviewed printed, empty when it passed
  (
    setup "reviewed-$3" > /dev/null
    one=$1 two=$2
    printf '%s\n' '{"rpc":"tools/call","tool":"list_events"}' > "$work/data/google-calls.jsonl"
    record_count() { echo 0; }
    review() { if [ "$1" = gmail ]; then echo "$one"; else echo "$two"; fi; }
    reviewed gmail calendar search_threads list_events
  )
}
if [ -z "$(reviewed_with '{"ok":"not checked"}' '{"ok":"checked"}' a)" ] \
  && [ -n "$(reviewed_with '{"err":"no server mail"}' '{"ok":"checked"}' b)" ]; then
  pass "a failed Review is red, though the other Review's call is in the record"
else
  fail "a failed Review is red, though the other Review's call is in the record"
fi
# Issues 1006 and 1079: open_home waits for Home's window, not for its page, so an ask for
# Settings made before the page has loaded is lost. A stand-in page that loads on the third script
# keeps only the asks made after that, and shows the place asked for; every test that opens
# Settings reaches it, so it asks again on each try.
slow_page() { # test -> what it reached
  (
    setup "slow-$1" > /dev/null
    : > "$work/scripts"
    open_home() { return 0; }
    home_is_open() { false; }
    gone_home() { :; }
    invoke() { :; }
    answer() { :; }
    js() {
      echo x >> "$work/scripts"
      if [ "$(grep -c . "$work/scripts")" -ge 3 ]; then
        case "$2" in *openSettings*) touch "$work/opened" ;; esac
      fi
      if [ -f "$work/opened" ]; then
        case "$2" in *dispatchEvent*) printf 'retention_days = "unlimited"\n' > "$work/data/config.toml" ;; esac
        echo true
      else
        echo false
      fi
    }
    case "$1" in
      a_setting_reaches_the_config)
        a_setting_reaches_the_config > /dev/null 2>&1
        grep -E '^(not )?ok a_setting_reaches_the_config$' "$tap"
        ;;
      restart_quits_a_test_copy)
        true &
        pid=$!
        binary="$scratch/none"
        restart_quits_a_test_copy > /dev/null 2>&1
        grep -E '^(not )?ok restart_quits_a_test_copy$' "$tap"
        ;;
      home_opens_once)
        home_opens_once > /dev/null 2>&1
        if grep -q 'no-settings' "$tap"; then echo "no settings"; else echo settings; fi
        ;;
      open_account) open_account && echo "account page" ;;
      languages_row) until_n 10 languages_row && echo "languages row" ;;
    esac
  )
}
got="$(slow_page a_setting_reaches_the_config), $(slow_page restart_quits_a_test_copy), $(slow_page home_opens_once), $(slow_page open_account), $(slow_page languages_row)"
want="ok a_setting_reaches_the_config, ok restart_quits_a_test_copy, settings, account page, languages row"
if [ "$got" = "$want" ]; then
  pass "every test that opens Settings asks again when its first ask is lost"
else
  fail "every test that opens Settings asks again when its first ask is lost (got: $got; want: $want)"
fi

# Spec 975 slice 4: a Draft's preview is its words and its enabled "Save draft" button (the label
# DraftPanel.svelte shows; the first hosted run looked for "Save" and saw no preview).
draft_with() { # label the page's button has -> ok when draft_shown passed
  (
    setup "draft-$1" > /dev/null
    label=$1
    page_has() { return 0; }
    js() { case "$2" in *"\"$label\""*) echo true ;; *) echo false ;; esac; }
    draft_shown && echo ok
  )
}
if [ "$(draft_with "Save draft")" = ok ] && [ -z "$(draft_with Save)" ]; then
  pass "a Draft's preview needs its Save draft button"
else
  fail "a Draft's preview needs its Save draft button"
fi
# Spec 975 slice 4, AC-32 over three starts (review of PR 1007): the end check runs in the last
# start, so it reads each earlier start's Keychain count, kept before it stopped, and every
# start's record.
earlier_starts() { # earlier Keychain count, earlier record, last record -> the test's line
  (
    setup earlier > /dev/null
    pid=4242
    mkdir -p "$work/slow/data" "$work/two/data"
    data_dir="$work/two/data"
    echo "main $1" > "$work/keychain-counts"
    printf '%s\n' "$2" | grep . > "$work/slow/data/google-calls.jsonl"
    printf '%s\n' "$3" | grep . > "$work/two/data/google-calls.jsonl"
    printf '%s\n' "$curl_out" > "$work/packets.txt"
    printf '%b' "$lost_none" > "$work/tcpdump.err"
    capture_pid=1
    capture_stop() { capture_pid=""; }
    curl() { echo 0; }
    the_google_stand_in_saw_nothing_forbidden > /dev/null 2>&1
    grep -E '^(not )?ok the_google_stand_in_saw_nothing_forbidden$' "$tap" | cut -c1-2
  )
}
got="$(earlier_starts 0 "$calls" "") $(earlier_starts 1 "$calls" "$calls") $(earlier_starts 0 "$forbidden" "$calls") $(earlier_starts none "$calls" "$calls")"
if [ "$got" = "ok no no no" ]; then
  pass "the end check reads every start: a Keychain call or a forbidden line in an earlier one is red"
else
  fail "the end check reads every start (calls only earlier, Keychain earlier, forbidden earlier, earlier count unread: $got, not ok no no no)"
fi

# Review of PR 1007: a count the rig did not answer is not a number, so a check on it fails
# instead of passing unread (AC-25's model requests).
count_unread() { # what /rig/requests answers -> rig_count's value
  (
    setup "count-$2" > /dev/null
    answer_body=$1
    rig_get() { printf '%s' "$answer_body"; }
    rig_count /rig/requests rig-email
  )
}
if [ "$(count_unread '{"rig-email":2}' a)" = 2 ] && [ "$(count_unread '{}' b)" = 0 ] \
  && [ -z "$(count_unread '' c)" ] && [ -z "$(count_unread 'nope' d)" ]; then
  pass "an unread count is not a number"
else
  fail "an unread count is not a number (2: $(count_unread '{"rig-email":2}' a), none: $(count_unread '{}' b), unread: $(count_unread '' c), bad: $(count_unread nope d))"
fi
# Verifier of PR 1007: AC-28's and AC-29's draft counts fail unread, as AC-25's request count does.
drafts_unread() { # test -> its tap
  (
    setup "drafts-$1" > /dev/null
    rig_get() { :; }
    "$1" > /dev/null 2>&1
    cat "$tap"
  )
}
got=""
for t in save_asks_gmail_and_saves_once drafts_off_before_approval_saves_nothing; do
  out=$(drafts_unread "$t")
  if echo "$out" | grep -q "^not ok $t\$" && echo "$out" | grep -q "draft count was not read"; then got="$got ok"; else got="$got no"; fi
done
if [ "$got" = " ok ok" ]; then
  pass "an unread draft count fails AC-28 and AC-29"
else
  fail "an unread draft count fails AC-28 and AC-29 ($got)"
fi
# A Home whose close asked first is destroyed from its page, which lands a moment later: gone_home
# waits for it, so the Dock test reads it gone before the reopen (#1026's run 50290541997 read it still open
# once, sent no reopen, and said "not opened").
slow_close=$(
  setup slowclose > /dev/null
  swiftc() { printf '#!/bin/sh\ntouch "%s/reopened"\n' "$work" > "${@: -1}"; chmod +x "${@: -1}"; }
  open() { :; }
  sleep() { :; }
  open_correction() { :; }
  correction_kept() { true; }
  at_home() { true; }
  # The close asks first and gives up; the destroy from the page lands after two reads.
  close_home() { rm -f "$work/reopened"; return 1; }
  js() { echo 2 > "$work/closing"; echo true; }
  # Open while the close lands (two reads), then closed until the reopen, then open again.
  home_is_open() {
    local left
    left=$(cat "$work/closing" 2> /dev/null || echo 0)
    if [ "$left" -gt 0 ]; then echo $((left - 1)) > "$work/closing"; return 0; fi
    [ -f "$work/reopened" ]
  }
  a_dock_click_keeps_the_correction
)
if grep -qx "ok a_dock_click_keeps_the_correction" <<< "$slow_close"; then
  pass "the Dock test waits for a closed Home to be gone"
else
  fail "the Dock test waits for a closed Home to be gone: $slow_close"
fi

# Spec 1037 AC-6c: automatic_config makes the rig's config Automatic: [models.commands] gone, the
# default model the cleanup stand-in's with no level, and the scored stand-in on a port of its
# own (AC-10: a Commands host that is not cleanup's).
auto_config=$(
  setup autoconfig > /dev/null
  printf '%s\n' '[models.default]' 'provider = "groq"' 'model = "openai/gpt-oss-20b"' 'reasoning = "low"' \
    '# [models.commands]' '[providers.rig-cleanup]' 'endpoint = "http://127.0.0.1:4321/v1"' \
    '[models.commands]' 'provider = "rig-cleanup"' 'model = "rig-commands"' '[models.chat]' \
    'provider = "rig-cleanup"' > "$work/config.toml"
  automatic_config "$work/config.toml" 4399 && cat "$work/config.toml"
)
if [ "$(grep -c '^\[models.commands\]' <<< "$auto_config")" = 0 ] && grep -q '^# \[models.commands\]' <<< "$auto_config" \
  && [ "$(sed -n 2,3p <<< "$auto_config" | tr '\n' ' ')" = 'provider = "rig-cleanup" model = "rig" ' ] \
  && ! grep -q '^reasoning = "low"' <<< "$auto_config" && ! grep -q 'rig-commands' <<< "$auto_config" \
  && grep -q '^\[models.chat\]' <<< "$auto_config" \
  && [ "$(grep -c '^endpoint = "http://127.0.0.1:4321/v1"' <<< "$auto_config")" = 1 ] \
  && [ "$(grep -c '^endpoint = "http://127.0.0.1:4399/v1"' <<< "$auto_config")" = 1 ] \
  && grep -q '^\[\[providers.rig-scored.models.commands\]\]' <<< "$auto_config"; then
  pass "automatic_config makes the rig's config Automatic, with the scored stand-in"
else
  fail "automatic_config makes the rig's config Automatic, with the scored stand-in: $(tr '\n' ' ' <<< "$auto_config")"
fi
# Spec 1293: what the meetings' tests say must not have happened. Each is red with its one fault.
# meet_with <stand-ins to change> <function and arguments>: what it says, empty when all is well.
meet_with() {
  (
    setup "meet-$RANDOM" > /dev/null
    mkdir -p "$work/logs" "$(meet_folder)"
    state='{"open":false,"recording":false,"meeting":null,"asked":0,"expired":0,"readings":4}'
    requests='{"rig":2}'
    said='{}'
    rows="0 1"
    meetings=0
    rig_get() {
      case $1 in
        /rig/meeting) echo "$state" ;;
        /rig/requests) echo "$requests" ;;
        /rig/said) echo "$said" ;;
        /rig/speech-starts) echo '[]' ;;
      esac
    }
    task_db() { case $1 in *"FROM meeting") echo "$meetings" ;; *) echo "$rows" ;; esac; }
    meet_open() { true; }
    meet_unlisted() { true; }
    # A route that is carried out, and one test's end: what the report says of it.
    status=200
    curl() { printf '%s\n%s' '{}' "$status"; }
    gone_home() { :; }
    meet_steps_over() { true; }
    clear_pill() { :; }
    # The sign, in the window server's list and to the accessibility reader.
    pid=42 level=100 on=1 name="Meeting sign" label="Recording. 1:05"
    # A picture is a file with how much red it has.
    rw() {
      case $1 in
        list) [ "$on" = unread ] || printf '7\t42\tHyperMe\t%s\t%s\t10\t20\t120\t30\t%s\n' "$level" "$on" "$name" ;;
        reds) cat "$2" 2> /dev/null ;;
        compare) if cmp -s "$2" "$3"; then echo "diff 0 1000"; else echo "diff 500 1000"; fi ;;
      esac
    }
    reader() {
      case $1 in
        tray) echo '{"role":"AXMenuBarItem","frame":[100,0,30,24]}' ;;
        *) jq -cn --arg l "$label" '{label: $l}' ;;
      esac
    }
    shoots=yes picture=200
    screencapture() {
      [ "$shoots" = yes ] || return 1
      echo "$picture" > "${*: -1}"
    }
    mkdir -p "$work/panel"
    sign_red() { meet_sign_red || echo "not red"; }
    # icon_now <check> <red in it now> [does the capture work]: against one taken before with 10.
    icon_now() {
      picture=10
      meet_icon before || echo "no picture before"
      picture=$2 shoots=${3:-yes}
      "$1" before || echo "no"
    }
    # What the pill's page says, what its card says, and whether the button was there to click.
    page="nothing was recorded. the red sign could not be shown." card='"Transcribe?"' click=true
    js() {
      local want
      case $2 in
        *"b.click()"*) echo "$click" ;;
        *"c.innerText"*) echo "$card" ;;
        *"innerText.toLowerCase"*)
          want=$(sed 's/.*includes(//; s/)$//' <<< "$2" | jq -r .)
          case $page in *"$want"*) echo true ;; *) echo false ;; esac
          ;;
      esac
    }
    sleep() { :; }
    told() { meet_told "Nothing was recorded" || echo "not told"; }
    answers() { meet_answer Transcribe || echo "not pressed"; }
    RIG_READER=reader
    sign_up() { meet_sign_up || echo "no sign"; }
    sign_gone() { meet_sign_gone || echo "a sign, or nothing to tell by"; }
    sign_at() { [ "$(meet_sign_seconds)" = "$1" ] || echo "not $1 s"; }
    report() { [ -z "$2" ] || echo "$2"; }
    routed() { meet "$@" > /dev/null; status=200; meet_report t ""; }
    closed() { meet_closed || echo "not closed by the app"; }
    eval "$1"
    shift
    "$@"
  )
}
meet_says_of() { # <1 a fault, 0 none> <what> <stand-ins to change> <function and arguments>
  local expected=$1 what=$2 said got=0
  shift 2
  said=$(meet_with "$@")
  if [ -n "$said" ]; then got=1; fi
  if [ "$got" = "$expected" ]; then pass "meetings: $what"; else fail "meetings: $what (it said: '$said')"; fi
}
left="2 requests, 0 speech sessions"
# As after a restart: nothing read since, and the reading still waits.
open_question='rows=waiting; state="{\"readings\":0}"'
# Each stand-in is run inside `meet_with`.
# shellcheck disable=SC2016
{
meet_says_of 0 "nothing happened without a yes" : meet_untouched 0 0
meet_says_of 1 "a stream asked for with no yes is seen" 'state=${state/\"asked\":0/\"asked\":1}' meet_untouched 0 0
meet_says_of 1 "an open stream is seen" 'state=${state/\"open\":false/\"open\":true}' meet_untouched 0 0
meet_says_of 1 "a meeting written with no yes is seen" 'meetings=1' meet_untouched 0 0
meet_says_of 1 "an app that does not answer proves nothing" 'state=""' meet_untouched 0 0
meet_says_of 0 "a route that is carried out is no fault" : routed start
meet_says_of 1 "a route that is refused is red" 'status=503' routed start
meet_says_of 1 "a route that gives no answer is red" 'status=000' routed say/them words
meet_says_of 0 "streams that the app closed are closed" : closed
meet_says_of 1 "streams that only their deadline closed are seen" 'state=${state/\"expired\":0/\"expired\":1}' closed
meet_says_of 0 "a deadline of an earlier test is not this one's" 'state=${state/\"expired\":0/\"expired\":1}; echo 1 > "$work/meet.expired"' closed
meet_says_of 0 "the sign on the screen is found" : sign_up
meet_says_of 1 "a sign that is not on the screen is not found" 'on=0' sign_up
meet_says_of 0 "a sign that went is gone" 'on=0' sign_gone
meet_says_of 1 "a sign that stays is seen" : sign_gone
meet_says_of 1 "#1364: a sign that came or went as the list was read is not gone" 'on="?"' sign_gone
meet_says_of 1 "#1364: nor is it on the screen" 'on="?"' sign_up
meet_says_of 1 "a sign that stays is seen in a list without names" 'name=""' sign_gone
meet_says_of 1 "a sign beside Hyper that stays is seen in it too" 'name="" level=20' sign_gone
meet_says_of 1 "windows that cannot be read prove nothing" 'on=unread' sign_gone
meet_says_of 0 "a red sign is red" : sign_red
meet_says_of 1 "a grey sign is not red" 'picture=0' sign_red
meet_says_of 1 "a sign with no picture is not red, whatever an old one shows" 'echo 200 > "$work/panel/meet-sign.png"; shoots=no' sign_red
meet_says_of 0 "a red icon is red" : icon_now meet_icon_red 200
meet_says_of 1 "an icon as before is not red" : icon_now meet_icon_red 10
meet_says_of 1 "an icon with no picture is not red, whatever an old one shows" 'echo 200 > "$work/panel/icon-now.png"' icon_now meet_icon_red 200 no
meet_says_of 0 "an icon as before is as before" : icon_now meet_icon_as 10
meet_says_of 1 "an icon that stays red is not as before" : icon_now meet_icon_as 200
meet_says_of 1 "an icon with no picture is not as before, whatever an old one shows" 'echo 10 > "$work/panel/icon-now.png"' icon_now meet_icon_as 10 no
meet_says_of 0 "why nothing was recorded is read" : told
meet_says_of 1 "another alert is not it" 'page="recording stopped. the red sign could not be shown."' told
meet_says_of 1 "another reason is not it" 'page="nothing was recorded. there is not enough room on the disk."' told
meet_says_of 1 "a page that says nothing tells nothing" 'page=""' told
meet_says_of 0 "a button of the card is pressed" : answers
meet_says_of 1 "a card without the button is not pressed" 'click=false' answers
meet_says_of 1 "a card that is not up is not pressed" 'card="\"\""' answers
meet_says_of 1 "a page that gives no answer is not a press" 'click=""' answers
meet_says_of 1 "a page that gives no card is not a press" 'card=""' answers
meet_says_of 0 "the time on the sign is read" : sign_at 65
meet_says_of 1 "a sign that does not say it records has no time" 'label="Stopped. 1:05"' sign_at 65
meet_says_of 0 "nothing came of a no" 'on=0' meet_nothing_since "0 0 0"
meet_says_of 1 "a sign after a no is seen" : meet_nothing_since "0 0 0"
meet_says_of 1 "sound kept after a no is seen" 'on=0; echo x > "$(meet_folder)/x"' meet_nothing_since "0 0 0"
meet_says_of 1 "a stream asked for after a no is seen" 'on=0; state=${state/\"asked\":0/\"asked\":2}' meet_nothing_since "0 0 0"
meet_says_of 1 "counts that could not be read prove nothing" 'on=0' meet_nothing_since "0 0"
# #1631: live words that were kept, without the recognizer's mark or cut short.
eval "$(grep -E '^MEET_(THEM|LIVE|ME_LATER)=' "$root/scripts/rig-e2e-lib.sh")"
live_store='task_db() { case $1 in *sqlite_master*) printf "task\\nnotice\\n" ;; *task*) echo "$task_row" ;; *) echo "$notice_row" ;; esac; }; task_row="1|Buy bread"; notice_row="2|Hello"'
kept_as() { # <file under the run's folder> <words>
  mkdir -p "$(dirname "$work/$1")"
  echo "$2" > "$work/$1"
  meet_live_kept
}
meet_says_of 0 "live words that are nowhere are not found" : meet_live_kept
for where in data/live.json data/history/history.sqlite3-wal data/hyperme.sqlite3 logs/warnings.log app.out; do
  meet_says_of 1 "live words with no mark are found in $where" : kept_as "$where" '{"words":"The pigeon sleeps upstairs"}'
done
for words in "$MEET_LIVE" "$MEET_ME_LATER"; do
  # Two words left at either end, in any case.
  meet_says_of 1 "the start of '$words' is found" : kept_as data/live.txt "$(cut -d' ' -f1,2 <<< "$words")"
  meet_says_of 1 "the end of '$words' is found" : kept_as data/live.txt "$(awk '{ print toupper($(NF - 1) " " $NF) }' <<< "$words")"
done
meet_says_of 0 "words that nobody said live are not taken for them" : kept_as data/live.txt "$MEET_THEM"
meet_says_of 1 "live words that were sent are seen" 'said="{\"1\":{\"chat\":[\"{The Kettle\"]}}"' meet_live_kept
meet_says_of 0 "a request with other words is not taken for them" 'said="{\"1\":{\"chat\":[\"{The ferry\"]}}"' meet_live_kept
meet_says_of 1 "requests that cannot be read are no proof about live words" 'said=""' meet_live_kept
elsewhere() { kept_as data/hyperme.sqlite3 "$MEET_LIVE" > /dev/null; meet_live_elsewhere; }
meet_says_of 0 "once read, the words are in the store" "$live_store" elsewhere
meet_says_of 1 "in a file beside the store they are seen" "$live_store; echo '$MEET_LIVE' > \"\$work/data/live.txt\"" elsewhere
meet_says_of 1 "in another table of it they are seen" "$live_store; notice_row='2|the pigeon'" elsewhere
meet_says_of 1 "tables that cannot be read are no proof about live words" 'task_db() { :; }' elsewhere
meet_says_of 0 "a deleted meeting left nothing" : meet_left m1 4 "$left"
meet_says_of 1 "a row left of a deleted meeting is seen" 'rows="1 1"' meet_left m1 4 "$left"
meet_says_of 1 "its folder left is seen" 'mkdir -p "$(meet_folder m1)"' meet_left m1 4 "$left"
meet_says_of 1 "a deleted meeting on the list is seen" 'meet_unlisted() { false; }' meet_left m1 4 "$left"
meet_says_of 1 "a deleted meeting that is read is seen" 'state=${state/\"readings\":4/\"readings\":5}' meet_left m1 4 "$left"
meet_says_of 1 "a deleted meeting that is sent is seen" 'requests="{\"rig\":3}"' meet_left m1 4 "$left"
meet_says_of 1 "requests that cannot be read prove nothing" 'requests=""' meet_left m1 4 "$left"
meet_says_of 0 "a meeting whose question is open waits" "$open_question" meet_still_waits m1
meet_says_of 1 "one that is read with its question open is seen" "$open_question; "'state="{\"readings\":1}"' meet_still_waits m1
meet_says_of 1 "one whose reading failed or ended is seen" "$open_question; rows=empty" meet_still_waits m1
meet_says_of 1 "one that is sent with its question open is seen" "$open_question; "'said="{\"1\":{\"m\":[\"x $MEET_THEM x\"]}}"' meet_still_waits m1
meet_says_of 1 "requests that cannot be read prove nothing of the question" "$open_question; said=''" meet_still_waits m1
meet_says_of 1 "words left in the store are seen" 'echo "x $MEET_DELETED x" > "$work/data/hyperme.sqlite3"' meet_left m1 4 "$left"
}
# #1356: the test of old sound over a real folder and a stand-in for the app, which looks at each
# change of the setting. `app` is what it does wrong, if anything.
old_sound() { # <app>
  (
    app=$1
    setup "oldsound-$1" > /dev/null
    mkdir -p "$(meet_folder m1)" "$(meet_folder other)"
    echo x > "$(meet_folder m1)/me.wav"
    echo x > "$(meet_folder other)/me.wav"
    echo kept > "$work/row"
    echo today > "$work/age"
    meet_begin() { echo m1; }
    meet_says() { :; }
    meet_stop() { true; }
    meet_text_is() { true; }
    meet_steps_over() { true; }
    meet_kept() { cat "$work/row"; }
    meet_make_old() { echo old > "$work/age"; echo 1; }
    meet_report() { if [ -z "$2" ]; then echo ok; else echo "$2"; fi; }
    sleep() { :; }
    until_n() { shift; "$@"; }
    meet_keep_sound() {
      if [ "$app" = eager ]; then echo gone > "$work/row"; fi
      if [ "$app" != never ] && [ "$(cat "$work/age")" = old ]; then
        if [ "$app" != once ] || [ "$(cat "$work/row")" = kept ]; then rm -rf "$(meet_folder m1)" 2> /dev/null; fi
        if [ "$app" = all ] && [ ! -e "$(meet_folder m1)" ]; then rm -rf "$(meet_folder other)" 2> /dev/null; fi
        echo gone > "$work/row"
      fi
      true
    }
    page_has() {
      local says=""
      if [ "$(cat "$work/row")" = gone ]; then
        says=$MEET_SOUND_GONE
        if [ -e "$(meet_folder m1)" ] && [ "$app" != lies ]; then says=$MEET_LEFT; fi
      fi
      [ "$2" = "$says" ]
    }
    old_meeting_sound_goes_and_a_failure_is_said
  )
}
for case in "well|ok" "never|at 31 days its sound is 'kept'" "eager|sound of today was deleted" \
  "lies|the page does not say that its sound could not be deleted" \
  "once|it was not tried again: 1 files are left" "all|other meetings had 1 files, and now 0"; do
  said=$(old_sound "${case%%|*}")
  if [ "$said" = "${case#*|}" ]; then pass "#1356: old sound, app '${case%%|*}'"; else fail "#1356: old sound, app '${case%%|*}' (it said: '$said')"; fi
done
# Spec 12 AC-12: what the request of a "remember" held, when the rig also shows the one before it, which
# had the other fact and the form's example. `app` is what it does wrong, if anything.
remembers() { # <app>
  (
    app=$1
    setup "remembers-$1" > /dev/null
    data_dir="$work/data" alex="$work/data/Knowledge/people/Alex Example.md"
    form='the form: \"prefers a call to email\"'
    mkdir -p "${alex%/*}"
    echo "- likes tea" > "$alex"
    echo 1 > "$work/asked"
    printf '{"1":{"rig":["%s. Alex Example likes tea"]}}' "$form" > "$work/said"
    rig_get() { case "$1" in /rig/requests) echo "{\"rig\":$(cat "$work/asked")}" ;; /rig/said) cat "$work/said" ;; esac; }
    remember_said() {
      echo "- prefers a call" >> "$alex"
      echo $(($(cat "$work/asked") + 1)) > "$work/asked"
      if [ "$app" = unseen ]; then return; fi
      jq -c --arg b "$form. Alex Example prefers a call$([ "$app" != leaks ] || echo ". Known: likes tea")" \
        '."1".rig += [$b]' "$work/said" > "$work/said.new" && mv "$work/said.new" "$work/said"
    }
    take_back() { grep -v "prefers a call" "$alex" > "$work/page"; mv "$work/page" "$alex"; }
    card_press() { if [ "$1" = Undo ]; then take_back; fi; }
    undo_on_page() { take_back; }
    page_has() { true; }
    open_home() { true; }
    gone_home() { :; }
    command_ended_as() { true; }
    clear_pill() { :; }
    shot() { :; }
    remember_a_fact > /dev/null 2>&1
    sed -n 's/^ok .*/ok/p; s/^#   //p' "$tap"
  )
}
for case in "well|ok" "leaks|the request had a fact of the page" \
  "unseen|the rig does not show the request, so what it held is not known"; do
  said=$(remembers "${case%%|*}")
  if [ "$said" = "${case#*|}" ]; then pass "AC-12: one remember's request, app '${case%%|*}'"; else fail "AC-12: one remember's request, app '${case%%|*}' (it said: '$said')"; fi
done
# Spec 12 AC-97: Forget's card made again keeps its button off for a second, and what any model gets
# afterwards is read. Everything before that card is as it should be.
forgets_again() { # <app>
  (
    app=$1
    setup "again-$1" > /dev/null
    data_dir="$work/data"
    echo 0 > "$work/let-go"
    echo 0 > "$work/looks"
    learn_restart() { true; }
    agent_opened() { true; }
    remember_said() { :; }
    known_has() { true; }
    clear_pill() { :; }
    invoke() { :; }
    chat_asks() { echo 7; }
    answer() { echo '{"ok":7}'; }
    turn_is() { true; }
    turns_of() { echo "answered:|answered:"; }
    open_home() { true; }
    home_is_open() { false; }
    forget_open() { true; }
    page_has() { true; }
    insert_times() { echo "pasted 9"; }
    inserts_kept() { true; }
    insert_verdict() { true; }
    key_pressed() { true; }
    in_progress() { true; }
    not_busy() { true; }
    newest_done() { echo 1; }
    newer_done() { true; }
    newest_failed() { echo 2; }
    newer_failed() { true; }
    kept_with_its_sound() { true; }
    sql() { echo "Your knowledge is changing right now. Try again in a moment."; }
    rig_post() { echo '{"hold_answer":true}'; }
    forget_waits() { true; }
    forget_hold() { true; }
    forget_held() { true; }
    forget_said() { true; }
    forget_kept() { :; }
    forget_let_go() { echo $(($(cat "$work/let-go") + 1)) > "$work/let-go"; }
    # The button is off for the first two looks at the card made again, or for good.
    js() {
      case "$2" in *"=== 'Forget' "*) ;; *) echo true; return ;; esac
      if [ "$(cat "$work/let-go")" = 1 ]; then
        echo $(($(cat "$work/looks") + 1)) > "$work/looks"
        if [ "$app" = stuck ] || [ "$(cat "$work/looks")" -le 2 ]; then echo false; return; fi
      fi
      echo true
    }
    asked_of() { if [ "$(cat "$work/let-go")" = 2 ]; then echo 2; else echo 1; fi; }
    # Before the last Forget two models have had the word, rightly. After it the agent's gets the question.
    rig_get() {
      local agent='"And when is it free?"' chat='"and cello before"' other="" terms="" after=""
      if [ "$app" = silent ] || { [ "$app" = stops ] && [ "$(cat "$work/let-go")" = 2 ]; }; then return; fi
      if [ "$(cat "$work/let-go")" = 2 ] && [ "$app" != unseen ]; then
        case "$app" in
          leaks) agent='"And when is it free? Alex Example plays the cello"' ;;
          elsewhere) other=',"rig-learning":["Alex Example plays the cello"]' ;;
          again) chat="$chat,\"Alex Example plays the cello\"" ;;
          spoken) terms=',{"vocabulary":["cello"]}' ;;
        esac
        after=",$agent"
      fi
      case "$1" in
        /rig/said) echo "{\"1\":{\"rig-agent\":[\"cello before\"$after],\"rig-chat\":[$chat]$other}}" ;;
        /rig/speech-starts) echo "[{\"vocabulary\":[\"cello\"]}$terms]" ;;
      esac
    }
    forget_while_chat_is_used > /dev/null 2>&1
    sed -n 's/^ok .*/ok/p; s/^#   //p' "$tap"
  )
}
for case in "well|ok" "stuck|Forget was not kept back again: true" \
  "leaks|its word was sent after Forget, to: rig-agent" "elsewhere|its word was sent after Forget, to: rig-learning" \
  "again|its word was sent after Forget, to: rig-chat" "spoken|its word was sent after Forget, to: speech" \
  "unseen|the rig does not show what the agent's model got" "silent|the rig does not show what was asked before" \
  "stops|the rig does not show what the agent's model got"; do
  said=$(forgets_again "${case%%|*}")
  if [ "$said" = "${case#*|}" ]; then pass "AC-97: Forget's card made again, app '${case%%|*}'"; else fail "AC-97: Forget's card made again, app '${case%%|*}' (it said: '$said')"; fi
done
# #1502: the test of the meetings' settings, with a stand-in for the app and its page. `app` is what
# it does wrong, if anything.
meet_choices() { # <app>
  (
    app=$1
    setup "choices-$1" > /dev/null
    mkdir -p "$(meet_folder m1)"
    echo x > "$(meet_folder m1)/me.wav"
    echo 0 > "$work/sent"
    printf 'cleanup = "off"\nkeep_sound = "30-days"\nmake_notes = true\n' > "$work/data/config.toml"
    saves() { sed "s/^$1 = .*/$1 = \"$2\"/" "$work/data/config.toml" > "$work/toml" && mv "$work/toml" "$work/data/config.toml"; }
    meet_settings() { true; }
    shot() { :; }
    invoke() { :; }
    answer() { echo '{"ok":null}'; }
    rig_get() { echo '{}'; }
    sleep() { :; }
    until_n() { shift; "$@"; }
    page_has() { true; }
    meet_open() { true; }
    meet_text() { cat "$work/text"; }
    echo "Others: $MEET_THEM"$'\n'"Me: $MEET_ME" > "$work/text"
    meet_step() { if grep -q '^cleanup = "cloud"' "$work/data/config.toml"; then echo "done"; fi; }
    meet_sent() { cat "$work/sent"; }
    meet_traffic() { cat "$work/sent"; }
    meet_quiet() { [ "$(meet_traffic)" = "$1" ]; }
    meet_tick() {
      local to=true
      if meet_in_config make_notes true; then to=false; fi
      sed "s/^make_notes = .*/make_notes = $to/" "$work/data/config.toml" > "$work/toml" && mv "$work/toml" "$work/data/config.toml"
    }
    meet_whole() {
      if meet_in_config cleanup cloud && { meet_in_config make_notes true || [ "$app" = always ]; } \
        || { meet_in_config cleanup off && [ "$app" = sends ]; }; then echo $(($(cat "$work/sent") + 1)) > "$work/sent"; fi
      echo m1
    }
    deletes() { rm -f "$(meet_folder m1)/me.wav"; }
    meet_pick() {
      if [ "$1" = "$MEET_WRITES" ]; then
        [ "$app" = forgets ] || saves cleanup "$2"
      elif [ "$app" = eager ]; then deletes; touch "$work/asks"
      elif [ "$app" = early ]; then saves keep_sound "$2"; touch "$work/asks"
      elif [ "$app" != silent ]; then touch "$work/asks"
      fi
    }
    meet_asks() { [ -e "$work/asks" ]; }
    meet_press() {
      saves keep_sound until-notes
      if [ "$app" != keeps ]; then deletes; fi
      if [ "$app" = text ]; then : > "$work/text"; fi
    }
    meet_report() { if [ -z "$2" ]; then echo ok; else echo "$2"; fi; }
    the_meeting_settings_are_followed
  )
}
for case in "well|ok" "forgets|Cloud was not saved" "silent|a limit that is met already does not ask" \
  "eager|sound was deleted before the yes" "early|the limit was saved before the yes" \
  "keeps|1 files of its sound are left" "text|its text went with the sound: ''" \
  "always|with the notes' switch off something was sent: 1, then 2" \
  "sends|with Off something was sent: 1, then 2"; do
  said=$(meet_choices "${case%%|*}")
  if [ "$said" = "${case#*|}" ]; then pass "#1502: meeting settings, app '${case%%|*}'"; else fail "#1502: meeting settings, app '${case%%|*}' (it said: '$said')"; fi
done
# Spec 1293, AC-36: the tests of a lost side and of a full disk, each with a stand-in for the app on a
# clock of its own, in seconds, that every look at the sign moves by one. `app` is what it does wrong.
own_clock() {
  echo 1000 > "$work/now"
  meet_clock() { cat "$work/now"; }
  passes() { echo $(($(cat "$work/now") + $1)) > "$work/now"; }
  sleep() { case $1 in [1-9]*) passes "$1" ;; esac; }
  meet_report() { if [ -z "$2" ]; then echo ok; else echo "$2"; fi; }
}
# Two files of sound for that many seconds, the second one's own.
wavs() { # <seconds of me> <seconds of them>
  mkdir -p "$(meet_folder m1)"
  head -c $(($1 * 32000 + 44)) /dev/zero > "$(meet_folder m1)/me.wav"
  head -c $(($2 * 32000 + 44)) /dev/zero > "$(meet_folder m1)/them.wav"
}
# Run 52734418370: `meetdisk` is the first start of its part, so no test before had made the folder that
# the sign is read into, and the reader never ran.
said=$(
  setup sign > /dev/null
  RIG_READER=reader
  reader() { echo '{"label":"Recording. 0:07"}'; }
  meet_sign_read
  cat "$work/panel/sign.jsonl"
)
if [ "$said" = '{"label":"Recording. 0:07"}' ]; then pass "AC-36: the sign is read in a run's empty folder"; else fail "AC-36: the sign is read in a run's empty folder (got: '$said')"; fi
side_lost() { # <app>
  (
    app=$1
    setup "lost-$1" > /dev/null
    own_clock
    : > "$work/gaps"
    : > "$work/text"
    RIG_READER=reader
    rig_get() { echo '{}'; }
    meet_begin() { meet_clock > "$work/began"; echo m1; }
    meet_recording() { [ "$app" != ends ]; }
    back() { # <side>: it is written down that it was lost
      local side=$1 from to
      [ -e "$work/lost.$1" ] || return 0
      from=$((($(cat "$work/lost.$1") - $(cat "$work/began")) * 1000))
      to=$((($(meet_clock) - $(cat "$work/began")) * 1000))
      rm "$work/lost.$1"
      case $app in
        unwritten) return ;;
        point) to=$from ;;
        swapped) if [ "$side" = me ]; then side=them; else side=me; fi ;;
      esac
      echo "$side|$from|$to" >> "$work/gaps"
    }
    meet() {
      case $1 in
        silent/them) touch "$work/zeros" ;;
        say/them) rm -f "$work/zeros"; echo "Others: $2" >> "$work/text" ;;
        say/me) echo "Me: $2" >> "$work/text" ;;
        lose/them) meet_clock > "$work/lost.them" ;;
        stuck/me) meet_clock > "$work/lost.me" ;;
        starts/now) back them; back me ;;
      esac
    }
    lost_for() { [ -e "$work/lost.$1" ] && echo $(($(meet_clock) - $(cat "$work/lost.$1"))); }
    reader() {
      local says="" long
      passes 1
      if [ "$app" = blind ]; then return; fi
      if [ -e "$work/zeros" ] || [ "$app" = sticky ]; then says="I can't hear the others yet"; fi
      long=$(lost_for them)
      if [ -n "$long" ]; then
        case $app in
          vague) says="I can't hear the others yet" ;;
          slow) if [ "$long" -ge 14 ]; then says="I can't hear the others"; fi ;;
          hasty) if [ "$long" -le 2 ]; then says="I can't hear the others"; fi ;;
          *) says="I can't hear the others" ;;
        esac
      fi
      long=$(lost_for me)
      if [ -n "$long" ] && [ "$long" -ge 4 ] && [ "$app" != mute ]; then says="I can't hear you"; fi
      if [ "$app" = never ]; then says=""; fi
      jq -cn --arg l "Recording. 0:07${says:+ · $says}" '{label: $l}'
    }
    meet_stop() {
      local long
      meet_clock > "$work/ended"
      long=$(($(cat "$work/ended") - $(cat "$work/began")))
      if [ "$app" = short ]; then wavs "$long" $((long - 6)); else wavs "$long" "$long"; fi
    }
    task_db() {
      case $1 in
        *"FROM meeting_gap"*) cat "$work/gaps" ;;
        *started_ms*) echo $(($(cat "$work/began") * 1000)) ;;
        *ended_ms*) echo $(($(cat "$work/ended") * 1000)) ;;
      esac
    }
    meet_text() { if [ "$app" = forgets ]; then head -1 "$work/text"; else cat "$work/text"; fi; }
    page_has() {
      local all
      all=$(awk -F'|' '{ who = $1 == "me" ? "Your side" : "The others\047 side"
        printf "%s was not recorded from %d:%02d to %d:%02d.\n", who, $2 / 60000, $2 / 1000 % 60, $3 / 60000, $3 / 1000 % 60 }' "$work/gaps")
      [ "$app" != unsaid ] && grep -qxF -e "$2" <<< "$all"
    }
    meeting_side_lost
  )
}
for case in "well|ok" "never|with nothing but zeros from the others the sign says ''" \
  "blind|with nothing but zeros from the others the sign says '?'" \
  "sticky|the others sounded, and the sign still says 'I can't hear the others yet'" \
  "vague|the others' stream ended, and after * the sign says 'I can't hear the others yet'" \
  "slow|the others' stream ended, and after * the sign says 'I can't hear the others'" \
  "hasty|nothing came back, and the sign says ''" \
  "mute|the microphone gives nothing more, and after * the sign says ''" \
  "ends|a lost side ended the recording*" "unwritten|two gaps were to be written down*" \
  "point|the gap of 'them' is written as*" "swapped|the gap of 'them' is written as 'me*" \
  "short|them.wav has * bytes for * ms" "forgets|the page shows as said*" \
  "unsaid|the page does not say 'The others' side was not recorded from *"; do
  said=$(side_lost "${case%%|*}")
  # shellcheck disable=SC2053 # a pattern
  if [[ $said == ${case#*|} ]]; then pass "AC-36: a lost side, app '${case%%|*}'"; else fail "AC-36: a lost side, app '${case%%|*}' (it said: '$said')"; fi
done
disk_full() { # <app>
  (
    app=$1
    setup "full-$1" > /dev/null
    own_clock
    mkdir -p "$work/meet-disk" "$(meet_folder)"
    echo 0 > "$work/asked"
    echo 0 > "$work/rows"
    echo Waiting > "$work/state"
    meet_disk_small() { [ "$app" != nowhere ]; }
    # What fills the disk is written as its size, a line each.
    head() { if [ "$1 ${3:-}" = "-c /dev/zero" ] && [ "$2" -gt 9000000 ]; then echo "$2"; else command head "$@"; fi; }
    meet_disk_free() { cat "$work/meet-disk/ballast" 2> /dev/null | awk '{ n += $1 } END { printf "%d\n", 1240000000 - n }'; }
    ends() { # <state> <title>
      local long
      rm "$work/recording"
      echo "$1" > "$work/state"
      [ "$app" = silent ] || echo "$2 $MEET_NO_ROOM" | tr '[:upper:]' '[:lower:]' > "$work/alert"
      [ "$app" = endless ] || meet_clock > "$work/ended"
      long=$(($(meet_clock) - $(cat "$work/began")))
      if [ "$app" = short ]; then wavs $((long - 5)) "$long"; else wavs "$long" "$long"; fi
    }
    looks() { # as the app does each second
      local limit=300000000
      case $app in strict) limit=1000000000 ;; careless) limit=0 ;; esac
      [ -e "$work/recording" ] && [ "$(meet_disk_free)" -lt "$limit" ] || return 0
      if [ "$app" = wrong ]; then ends "Closed(Fault(NotWritten))" "Recording stopped"; else ends "Closed(Fault(DiskFull))" "Recording stopped"; fi
    }
    rig_get() {
      looks
      jq -cn --arg s "$(cat "$work/state")" --argjson r "$([ -e "$work/recording" ] && echo true || echo false)" --argjson a "$(cat "$work/asked")" \
        '{state: $s, recording: $r, open: $r, meeting: (if $r then "m1" else null end), asked: $a, expired: 0}'
    }
    meet() { case $1 in say/them) echo "Others: $2" >> "$work/text" ;; say/me) echo "Me: $2" >> "$work/text" ;; esac; }
    meet_ask() { true; }
    meet_answer() {
      local limit=1000000000
      if [ "$app" = greedy ]; then limit=300000000; fi
      if [ "$(meet_disk_free)" -lt "$limit" ]; then
        [ "$app" = mute ] || echo "nothing was recorded $MEET_NO_ROOM" | tr '[:upper:]' '[:lower:]' > "$work/alert"
        if [ "$app" = leaves ]; then echo 1 > "$work/rows"; fi
        return
      fi
      meet_clock > "$work/began"
      touch "$work/recording"
      echo Recording > "$work/state"
      echo 2 > "$work/asked"
    }
    page_has() { grep -qF -e "$(tr '[:upper:]' '[:lower:]' <<< "$2")" "$work/alert" 2> /dev/null; }
    clear_pill() { : > "$work/alert"; }
    meet_sign_gone() { [ ! -e "$work/recording" ]; }
    task_db() {
      case $1 in
        *"count(*) FROM meeting"*) cat "$work/rows" ;;
        *started_ms*) echo $(($(cat "$work/began") * 1000)) ;;
        *ended_ms*) [ ! -e "$work/ended" ] || echo $(($(cat "$work/ended") * 1000)) ;;
      esac
    }
    meet_open() { true; }
    meet_text() { if [ "$app" = forgets ]; then head -1 "$work/text"; else cat "$work/text"; fi; }
    meeting_disk_full
    [ ! -e "$work/meet-disk/ballast" ] || echo "the disk is left full"
  )
}
for case in "well|ok" "nowhere|the sound does not go to the small disk, so nothing is filled" \
  "greedy|with 900 MB left it does not say that nothing was recorded*" \
  "mute|with 900 MB left it does not say that nothing was recorded*" \
  "leaves|with 900 MB left: there are 1 meetings, not 0" "strict|it stopped with 600 MB left*" \
  "careless|it goes on with 250 MB left*" "wrong|it did not end for the disk*" \
  "silent|it does not say why it stopped" "endless|its end is ''*" \
  "short|me.wav has * bytes for * ms" "forgets|the page shows as said*"; do
  said=$(disk_full "${case%%|*}")
  # shellcheck disable=SC2053 # a pattern
  if [[ $said == ${case#*|} ]]; then pass "AC-36: a full disk, app '${case%%|*}'"; else fail "AC-36: a full disk, app '${case%%|*}' (it said: '$said')"; fi
done
# The small disk, with a stand-in for hdiutil: made, and taken away whatever went wrong. A disk that is
# mounted has a file in it here, which must never be deleted by its path.
small_disk() { # <what hdiutil fails at> <commands>
  (
    fails=$1
    setup "disk-$RANDOM" > /dev/null
    say() { echo "$1" >> "$work/said"; }
    hdiutil() {
      echo "$*" >> "$work/hdiutil"
      case "$fails $*" in "$1 $1 "*) return 1 ;; "busy detach "*-force) ;; "busy detach "* | "stuck detach "*) return 1 ;; esac
      case $1 in
        create) touch "${*: -1}" ;;
        attach) echo data > "$work/meet-disk/on-it" ;;
        detach) rm -rf "$work/meet-disk/on-it" "$work/meet-disk/meetings" ;;
      esac
    }
    export RUNNER_ENVIRONMENT=github-hosted
    eval "$2"
    echo "$(cut -d' ' -f1 "$work/hdiutil" 2> /dev/null | command paste -sd' ' -)|$(find "$work" -maxdepth 1 -name 'meet-disk*' ! -name '*.txt' | sed 's|.*/||' | sort | command paste -sd' ' -)|$(cat "$work/said" 2> /dev/null)"
  )
}
# shellcheck disable=SC2016 # run inside small_disk
{
made='meet_disk_make "$work/data" || echo "not made"'
while IFS='#' read -r what fails run want; do
  said=$(small_disk "$fails" "$run")
  # shellcheck disable=SC2053 # a pattern
  if [[ $said == $want ]]; then pass "AC-36: the small disk, $what"; else fail "AC-36: the small disk, $what (got: '$said')"; fi
done << CASES
made, and the sound goes to it#none#$made; [ "\$(readlink "\$work/data/meetings")" = "\$work/meet-disk/meetings" ] || echo "no link"#create attach|meet-disk meet-disk.sparseimage|
taken away#none#$made; meet_disk_gone; meet_disk_gone#create attach detach||
one that cannot be created#create#$made#not made*create detach||*was not made*
one that cannot be attached#attach#$made#not made*create attach detach||*was not made*
one that is busy is forced#busy#$made; meet_disk_gone#create attach detach detach||
one that stays is said, and nothing on it deleted#stuck#$made; meet_disk_gone; [ -e "\$work/meet-disk/on-it" ] || echo deleted#create attach detach detach|meet-disk|*still there*
none on a person's Mac#none#RUNNER_ENVIRONMENT=; $made#not made*||*no small disk outside*
CASES
}
if [ "$(grep -cxF "trap 'stop; meet_disk_gone; capture_stop' EXIT" "$root/scripts/rig-e2e.sh")" = 1 ] \
  && [ "$(grep -cx '  meet_disk_gone' "$root/scripts/rig-e2e.sh")" = 2 ]; then
  pass "AC-36: the small disk goes at the next start, at the end and on any other exit"
else
  fail "AC-36: the small disk goes at the next start, at the end and on any other exit"
fi
# On any other disk than the small one nothing is written.
if (setup nofill > /dev/null; mkdir -p "$(meet_folder)" "$work/meet-disk"; ! meet_disk_leave 1000 && [ ! -e "$work/meet-disk/ballast" ]); then
  pass "AC-36: a disk that is not the small one is not filled"
else
  fail "AC-36: a disk that is not the small one is not filled"
fi
# PR 1091's run 50417365391: after automatic_config the config names the cleanup stand-in's port
# twice, and the end check read `auto`'s Keychain count as none. The rig's reads still reach it.
auto_url=$(
  setup autourl > /dev/null
  data_dir="$work/data"
  printf '%s\n' '[models.default]' 'provider = "groq"' '[providers.rig-cleanup]' \
    'endpoint = "http://127.0.0.1:4321/v1"' > "$data_dir/config.toml"
  automatic_config "$data_dir/config.toml" && rig_url /rig/keychain-calls
)
if [ "$auto_url" = "http://127.0.0.1:4321/rig/keychain-calls" ]; then
  pass "an Automatic config's rig reads reach the cleanup stand-in"
else
  fail "an Automatic config's rig reads reach the cleanup stand-in (read: $(tr '\n' ' ' <<< "$auto_url"))"
fi
if (setup autonone > /dev/null && printf '[models.default]\n' > "$work/config.toml" && ! automatic_config "$work/config.toml"); then
  pass "automatic_config fails on a config with no cleanup stand-in"
else
  fail "automatic_config fails on a config with no cleanup stand-in"
fi
# Spec 922 (slice 1c-3): agent_config makes a config that still reads as TOML, whose Commands model
# has a score and whose [models.agent] is a marked model at the same level; the switch stays as it
# ships. The input has the lines the rig writes (rig.rs, config_text).
agent_toml=$(
  setup agentconfig > /dev/null
  printf '%s\n' '[commands]' '# work_it_out = true' '[models.commands]' 'provider = "rig-cleanup"' 'model = "rig-commands"' \
    '[models.chat]' 'provider = "rig-cleanup"' 'model = "rig-chat"' '[providers.rig-cleanup]' \
    'endpoint = "http://127.0.0.1:4321/v1"' '[[providers.rig-cleanup.models]]' 'id = "rig"' 'tools = true' \
    '[[providers.rig-cleanup.models]]' 'id = "rig-commands"' 'tools = true' \
    '[[providers.rig-cleanup.models]]' 'id = "rig-chat"' 'tools = true' > "$work/config.toml"
  agent_config "$work/config.toml" && python3 - "$work/config.toml" << 'EOF'
import sys, tomllib
c = tomllib.load(open(sys.argv[1], "rb"))
models = {m["id"]: m for m in c["providers"]["rig-cleanup"]["models"]}
agent, commands = c["models"]["agent"], c["models"]["commands"]
fit, scored = models[agent["model"]], models["rig-commands"]
assert "work_it_out" not in c["commands"]
assert commands["reasoning"] == scored["commands"][0]["reasoning"] == "off"
assert fit["agent"][0]["reasoning"] == agent["reasoning"] and fit["price_input_per_million_usd"] == 0
assert [i for i, m in models.items() if "agent" in m] == ["rig-agent"] and set(models["rig"]) == {"id", "tools"}
print("ok")
EOF
)
if [ "$agent_toml" = ok ]; then
  pass "agent_config gives the rig a model that may run the agent, the switch left off"
else
  fail "agent_config gives the rig a model that may run the agent, the switch left off: $agent_toml"
fi
if (setup agentnone > /dev/null && printf '[models.commands]\nmodel = "another"\n' > "$work/config.toml" && ! agent_config "$work/config.toml"); then
  pass "agent_config fails on a config without the rig's Commands model"
else
  fail "agent_config fails on a config without the rig's Commands model"
fi
# No shipped catalogue or config marks a model as fit for the agent: only the rig's own file does.
if ! grep -rqE '^\[\[(providers\.[a-z0-9-]+\.)?models\.agent\]\]' "$root/crates" --include='*.toml'; then
  pass "no shipped file marks a model as fit for the agent"
else
  fail "no shipped file marks a model as fit for the agent"
fi
# only_searches takes the searches of the question and nothing else sent to Google.
search='{"tool":"list_events","arguments":{"fullText":"Ana","startTime":"a","endTime":"b","orderBy":"startTimeDesc","pageSize":250}}'
searches() { (setup agentsent > /dev/null; printf '%s\n' "$@" | only_searches Ana 2); }
if searches "$search" "${search/\"pageSize\"/\"pageToken\":\"1\",\"pageSize\"}" \
  && ! searches "$search" && ! searches "$search" "${search/Ana/Ana Ruiz, lunch}" \
  && ! searches "$search" "${search/list_events/search_threads}" && ! searches "$search" "${search/\"orderBy\"/\"note\":\"x\",\"orderBy\"}"; then
  pass "only_searches refuses other words, another tool, another argument and a missing page"
else
  fail "only_searches refuses other words, another tool, another argument and a missing page"
fi
# The agent's scenario reads as TOML, with a transcript for each press its tests make, and each of
# its calls' arguments reads as JSON.
agent_said=$(
  setup agentscript > /dev/null
  { echo '[speech]'; echo "transcripts = $AGENT_SPOKEN"; echo '[cleanup]'; echo 'text = "x"'; agent_script; } > "$work/s.toml"
  python3 - "$work/s.toml" << 'EOF'
import json, sys, tomllib
s = tomllib.load(open(sys.argv[1], "rb"))
for c in s["commands"]:
    for call in [c, *c.get("with", [])]:
        json.loads(call["arguments"])
print(len(s["speech"]["transcripts"]), len(s["commands"]), len(s["cleanup"]["replies"]))
EOF
)
presses=$(sed -n '/^agent_door_closed()/,/^# These tests run in three starts/p' "$root/scripts/rig-e2e-lib.sh" | grep -cE '! say_(next|over)')
# One press is in a loop of two, and one is held longer (agent_card_waits_for_a_dictation); one is of the
# second start, which has a transcript of its own (agent_event_waits_for_enter).
if [ "$agent_said" = "21 77 22" ] && [ "$presses" = 20 ]; then
  pass "the agent's start has its calls, its words and a transcript for each press"
else
  fail "the agent's start has its calls, its words and a transcript for each press: $agent_said, $presses"
fi
# The second start has one transcript, "yes": with another press before it, the word said to the card would
# be another.
two_presses=$(for t in $(sed -n 's/^ *\(agent_event_waits_for_enter.*\)) echo agenttwo ;;$/\1/p' "$root/scripts/rig-e2e-lib.sh" | tr -d '|'); do
  sed -n "/^$t()/,/^}/p" "$root/scripts/rig-e2e-lib.sh"
done | grep -cE '! say_(next|over)')
if [ "$two_presses" = 1 ] && grep -qF 'agenttwo ]; then echo '"'"'transcripts = ["yes"]'"'" "$root/scripts/rig-e2e.sh"; then
  pass "the agent's second start says yes, once"
else
  fail "the agent's second start says yes, once: $two_presses presses"
fi
# A reply's words are looked for in the whole request: words that the agent's tools or rules hold too
# would give that answer to every question.
agent_words=$(
  setup agentwords > /dev/null
  agent_script > "$work/s.toml"
  python3 - "$work/s.toml" "$root"/crates/hyperme-core/src/agent/{calendar,mail,todos,request}.rs << 'EOF'
import re, sys, tomllib
code = "".join(open(f, encoding="utf-8").read().split("#[cfg(test)]")[0] for f in sys.argv[2:])
code = re.sub(r"(?m)^\s*//.*$", "", code)
said = [r["said_has"] for r in tomllib.load(open(sys.argv[1], "rb"))["cleanup"]["replies"] if "system_has" in r]
print(len(said), [w for w in said if w in code])
EOF
)
if [ "$agent_words" = "18 []" ]; then
  pass "no reply of the agent's answers by words its tools or rules hold"
else
  fail "no reply of the agent's answers by words its tools or rules hold: $agent_words"
fi
# A test turns off only commands that the settings let a person turn off.
switchable=$(sed -n '/const SWITCHABLE/,/];/p' "$root/crates/hyperme-core/src/commands/tools.rs")
switched=$(grep -oE 'commands_tool_set .*"name\\*":\\*"[a-z_]+' "$root/scripts/rig-e2e-lib.sh" | grep -oE '[a-z_]+$' | sort -u)
not_switchable=$(for name in $switched; do
  grep -qE "\"$name\"|\b$(tr '[:lower:]' '[:upper:]' <<< "$name")\b" <<< "$switchable" || echo "$name"
done)
if [ -n "$switchable" ] && [ -n "$switched" ] && [ -z "$not_switchable" ]; then
  pass "the tests turn off only commands that can be turned off"
else
  fail "the tests turn off only commands that can be turned off: ${not_switchable:-nothing to check}"
fi
# A draft's request holds the chat's earlier questions: one with words Chat is answered by gets that answer
# in the place of the draft.
draft_chats=$(
  setup draftchats > /dev/null
  agent_script > "$work/s.toml"
  # shellcheck disable=SC2154 # set by the sourced library
  for t in $(tr ' ' '\n' <<< "$tests" | grep '^agent_'); do
    body=$(declare -f "$t")
    grep -q draft_shown <<< "$body" || continue
    # A chat started (thread null) begins the list again; a draft closes it.
    while IFS= read -r line; do
      if [[ "$line" == *' null "'* || "$line" == *'thread'*':null'* ]]; then since=""; fi
      if [[ "$line" =~ chat_asks\ [^\ ]+\ [^\ ]+\ \"\$?([^\"]+)\" ]]; then
        asked=${BASH_REMATCH[1]}
        if [[ "$asked" == AGENT_* ]]; then asked=${!asked}; fi
        since="$since$t"$'\t'"$asked"$'\n'
      fi
      if [[ "$line" == *draft_shown* ]]; then printf '%s' "$since"; fi
    done <<< "$body"
    since=""
  done > "$work/asked.tsv"
  python3 - "$work/s.toml" "$work/asked.tsv" << 'EOF'
import sys, tomllib
plain = [r["said_has"] for r in tomllib.load(open(sys.argv[1], "rb"))["cleanup"]["replies"] if "system_has" not in r and r["said_has"] != "make it shorter"]
rows = [line.rstrip("\n").split("\t") for line in open(sys.argv[2], encoding="utf-8")]
print(len(rows) > 5 and len(plain) > 2, sorted({t for t, q in rows for w in plain if w in q}))
EOF
)
if [ "$draft_chats" = "True []" ]; then
  pass "no draft's chat has a question that Chat is answered by"
else
  fail "no draft's chat has a question that Chat is answered by: $draft_chats"
fi
# The two accounts of the agent's starts read as TOML: the same events, no mail in both, their newest
# inbox mail of one date (both are moved by the same days), and a thread too long to be read whole.
agent_seeded=$(
  setup agentseeds > /dev/null
  agent_seeds "$root/rig/google" "$work"
  python3 - "$work/seed.toml" "$work/studio.toml" << 'EOF'
import sys, tomllib
diary, studio = (tomllib.load(open(f, "rb")) for f in sys.argv[1:])
ids = [{t["id"] for t in s["threads"]} for s in (diary, studio)]
newest = [max(m["internal_date"] for t in s["threads"] for m in t["messages"] if "INBOX" in m.get("labels", [])) for s in (diary, studio)]
long = sum(len(m["body"]) for t in diary["threads"] if t["id"] == "thread-minutes" for m in t["messages"])
print(diary["events"] == studio["events"], not ids[0] & ids[1], newest[0] == newest[1], long > 16000)
EOF
)
if [ "$agent_seeded" = "True True True True" ]; then
  pass "the agent's two accounts have the same events and other mail"
else
  fail "the agent's two accounts have the same events and other mail: $agent_seeded"
fi
# When the card says an event starts, moved with the seed: the same time of day, the day before the
# run's when the newest mail is, and the year only when it is another.
agent_when=$(
  setup agentwhen > /dev/null
  export TZ=UTC
  mkdir -p "$work/agent"
  echo $((1796900000 + 86400 * 3 + 60)) > "$work/agent/dated.at"
  agent_starts 1792501200
)
if [[ "$agent_when" =~ ^Fri\ 23\ Oct(\ 2026)?,\ 13:00$ ]]; then
  pass "agent_starts says a seeded event's start as the card does"
else
  fail "agent_starts says a seeded event's start as the card does: $agent_when"
fi
# The Privacy test is ok only when the row turns from the default's to the scored stand-in's once
# the key is saved.
privacy_with() { # row before the key, row after -> the test's line
  (
    setup "privacy-$RANDOM" > /dev/null
    printf '%s\n' "$1" > "$work/row"
    after=$2
    open_home() { :; }
    gone_home() { :; }
    privacy_selects() { true; }
    commands_row() { cat "$work/row"; }
    invoke() { printf '%s\n' "$after" > "$work/row"; }
    answer() { echo '{"ok":null}'; }
    privacy_names_the_automatic_commands_provider > /dev/null 2>&1
    grep -E '^(not )?ok privacy_names_the_automatic_commands_provider$' "$tap"
  )
}
default_row="Rig cleanup | Voice commands · rig"
scored_row="Rig scored commands | Voice commands · rig-scored"
if [ "$(privacy_with "$default_row" "$scored_row")" = "ok privacy_names_the_automatic_commands_provider" ] \
  && [ "$(privacy_with "$default_row" "$default_row")" = "not ok privacy_names_the_automatic_commands_provider" ] \
  && [ "$(privacy_with "$scored_row" "$scored_row")" = "not ok privacy_names_the_automatic_commands_provider" ]; then
  pass "the Privacy test needs the default's row without the key and the scored stand-in's with it"
else
  fail "the Privacy test needs the default's row without the key and the scored stand-in's with it"
fi

# Spec 1037 R-16: the Commands Test check is ok only when Test answers ok, its picked model's count
# rises and the shown model's does not (the mutants of PR 1091: Ok(0) at once, or the shown model
# tested). The stand-in's counts: picked and shown, before and after Test.
commands_test_with() { # Test's answer, picked after, shown after -> the test's line
  (
    setup "cmdtest-$RANDOM" > /dev/null
    test_answer=$1 pick_count=$2 shown_count=$3
    invoke() { if [ "$1" = test ]; then touch "$work/tested"; fi; }
    answer() { if [ "$1" = test ]; then echo "$test_answer"; else echo '{"ok":null}'; fi; }
    rig_count() {
      if [ ! -f "$work/tested" ]; then echo 0
      elif [ "$2" = rig-scored-pick ]; then echo "$pick_count"
      else echo "$shown_count"; fi
    }
    a_commands_test_checks_the_model_picked > /dev/null 2>&1
    grep -E '^(not )?ok a_commands_test_checks_the_model_picked$' "$tap"
  )
}
verdicts="$(commands_test_with '{"ok":12}' 1 0 | cut -c1-2) $(commands_test_with '{"ok":0}' 0 0 | cut -c1-2)"
verdicts="$verdicts $(commands_test_with '{"ok":12}' 0 1 | cut -c1-2) $(commands_test_with '{"ok":12}' 1 1 | cut -c1-2)"
verdicts="$verdicts $(commands_test_with '{"err":"no"}' 1 0 | cut -c1-2) $(commands_test_with '{"ok":12}' '' 0 | cut -c1-2)"
if [ "$verdicts" = "ok no no no no no" ]; then
  pass "the Commands Test check needs an ok answer, a request to the picked model and none to the shown one"
else
  fail "the Commands Test check needs an ok answer, a request to the picked model and none to the shown one ($verdicts, not ok no no no no no)"
fi

# Spec 1037 AC-10: the joined-call check is ok only when the key is saved, the press is sent, the
# scored stand-in's own port is sent the words once and no other port at all (reviews of PR 1097:
# the scored model's name on cleanup's port is a failure), and the trace shows a joined call. The
# stand-in's record and the trace store, before the press and after it.
joined_with() { # key, press, scored port after, cleanup port after, joined traces after -> line
  (
    setup "joined-$RANDOM" > /dev/null
    key_answer=$1 press_answer=$2 told_scored=$3 told_cleanup=$4 traced=$5
    printf '%s\n' '[providers.rig-cleanup]' 'endpoint = "http://127.0.0.1:4321/v1"' \
      '[providers.rig-scored]' 'endpoint = "http://127.0.0.1:4399/v1"' > "$work/data/config.toml"
    invoke() { :; }
    answer() { echo "$key_answer"; }
    rig_post() { touch "$work/pressed"; echo "$press_answer"; }
    sql() { if [ -f "$work/pressed" ]; then echo "$traced"; else echo 0; fi; }
    rig_get() {
      if [ ! -f "$work/pressed" ]; then
        echo '{"4399":{"rig-scored":["<command>other</command>"]},"4321":{"rig":["x"]}}'
      else
        jq -nc --argjson s "$told_scored" --argjson c "$told_cleanup" --arg w "{\"content\":\"<command>$joined_words</command>\"}" \
          '{"4399": {"rig-scored": ([range($s)] | map($w))}, "4321": {"rig-scored": ([range($c)] | map($w))}}'
      fi
    }
    a_spoken_command_reaches_only_the_commands_host > /dev/null 2>&1
    grep -E '^(not )?ok a_spoken_command_reaches_only_the_commands_host$' "$tap"
  )
}
sent='{"sent":"press"}'
verdicts="$(joined_with '{"ok":null}' "$sent" 1 0 1 | cut -c1-2) $(joined_with '{"ok":null}' "$sent" 0 0 1 | cut -c1-2)"
verdicts="$verdicts $(joined_with '{"ok":null}' "$sent" 2 0 1 | cut -c1-2) $(joined_with '{"ok":null}' "$sent" 1 1 1 | cut -c1-2)"
verdicts="$verdicts $(joined_with '{"ok":null}' "$sent" 0 1 1 | cut -c1-2) $(joined_with '{"ok":null}' "$sent" 1 0 0 | cut -c1-2)"
verdicts="$verdicts $(joined_with '{"err":"no"}' "$sent" 1 0 1 | cut -c1-2) $(joined_with '{"ok":null}' '{"why":"no app yet"}' 1 0 1 | cut -c1-2)"
if [ "$verdicts" = "ok no no no no no no no" ]; then
  pass "the joined-call check needs the words on the scored port once, on no other port, and a joined trace"
else
  fail "the joined-call check needs the words on the scored port once, on no other port, and a joined trace ($verdicts, not ok no no no no no no no)"
fi

# #1567 (its review): the tests of one start stand together. A start entered twice writes its
# config twice (`auto`: a table twice, which the app refuses), and the second half is not run.
starts_in_order() { # the starts of the tests given, or of the run's own, a line each time one is entered
  (
    setup starts > /dev/null
    for t in ${1:-$tests}; do start_of "$t"; done | grep . | uniq
  )
}
entered_again() { starts_in_order "$@" | sort | uniq -d; }
if [ -z "$(entered_again)" ] && [ "$(starts_in_order | grep -cx selected)" = 1 ] \
  && [ "$(entered_again "a_spoken_command_reaches_only_the_commands_host the_selected_text_goes_only_when_the_words_refer_to_it the_commands_model_is_set_under_advanced")" = auto ]; then
  pass "no start is entered twice"
else
  fail "no start is entered twice (entered again: $(entered_again | paste -sd' ' -))"
fi

# #1567: the selected text's check is ok only when the model got the commands, with the selected
# text in the last one alone, only the second's card says it was left out, and the one that was not
# understood sends it by its button and not before.
# The selected text sent with the first, second and last (0 or 1), each one's note (0 or 1), and
# whether the button sends it (1, the default), whether the third's card names the agent's switch (1) -> line
selected_with() {
  (
    setup "selected-$RANDOM" > /dev/null
    sent_with=("$1" "$2" 0 "$3") noted=("$4" "$5" 1 "$6") button="${7:-1}" names_switch="${8:-0}"
    titles=("$SELECTED_NONE" "$SELECTED_MAYBE" "$SELECTED_LOST" "$SELECTED_THIS")
    : > "$work/presses"
    rm -f "$work/included"
    presses() { grep -c . "$work/presses"; }
    invoke() { :; }
    answer() { echo '{"ok":null}'; }
    shot() { :; }
    rig_post() { echo press >> "$work/presses"; echo '{"sent":"press"}'; }
    rig_get() {
      local i n bodies=()
      n=$(presses)
      for ((i = 0; i < n; i++)); do
        bodies+=("${titles[i]}$([ "${sent_with[i]}" = 1 ] && echo " <selection>$SELECTED_TEXT")")
      done
      if [ -e "$work/included" ] && [ "$button" = 1 ]; then
        bodies+=("$SELECTED_LOST <selection>$SELECTED_TEXT")
      fi
      jq -nc '{"4321": {"rig": $ARGS.positional}}' --args "${bodies[@]}"
    }
    press_pill() { if [ "$1" = "$INCLUDE_SELECTED" ]; then touch "$work/included"; fi; }
    pill_button() {
      case "$(presses),$1" in
        "3,$INCLUDE_SELECTED") [ ! -e "$work/included" ] ;;
        "3,Try again") true ;;
        3,*) false ;;
        "$(presses),$INCLUDE_SELECTED") false ;;
        *) [ "$1" = Undo ] ;;
      esac
    }
    pill_text() { :; }
    page_has() {
      case "$2" in
        *"has no model yet") [ "$names_switch" = 1 ] ;;
        *) [ "${noted[$(($(presses) - 1))]}" = 1 ] ;;
      esac
    }
    the_selected_text_goes_only_when_the_words_refer_to_it > /dev/null 2>&1
    grep -E '^(not )?ok the_selected_text_goes_only_when_the_words_refer_to_it$' "$tap" | cut -c1-2
  )
}
verdicts="$(selected_with 0 0 1 0 1 0) $(selected_with 1 0 1 0 1 0) $(selected_with 0 1 1 0 1 0)"
verdicts="$verdicts $(selected_with 0 0 0 0 1 0) $(selected_with 0 0 1 0 0 0) $(selected_with 0 0 1 1 1 0)"
verdicts="$verdicts $(selected_with 0 0 1 0 1 0 0) $(selected_with 0 0 1 0 1 0 1 1)"
if [ "$verdicts" = "ok no no no no no no no" ]; then
  pass "the selected text's check needs it in the last command alone, and the second's card to say so"
else
  fail "the selected text's check needs it in the last command alone, and the second's card to say so ($verdicts, not ok no no no no no no no)"
fi

# Spec 1037 AC-13 (review of PR 1105): the Advanced test reads the config of the start it runs in
# (data_dir), not main's: a pick in `auto` with main's config holding another pick is found, and
# Automatic there is not hidden by main's section.
advanced_config() { # main's model, auto's model or none -> picked,no-section
  (
    setup advanced > /dev/null
    mkdir -p "$work/auto/data"
    printf '[models.commands]\nprovider = "rig-cleanup"\nmodel = "%s"\n' "$1" > "$work/data/config.toml"
    if [ "$2" = none ]; then : > "$work/auto/data/config.toml"; else
      printf '[models.commands]\nprovider = "rig-scored"\nmodel = "%s"\n' "$2" > "$work/auto/data/config.toml"; fi
    data_dir="$work/auto/data"
    picked_in_config && printf yes || printf no
    printf ,
    no_commands_section && printf yes || printf no
  )
}
got="$(advanced_config rig-commands rig-scored-pick) $(advanced_config rig-scored-pick none) $(advanced_config rig-commands rig-scored)"
if [ "$got" = "yes,no no,yes no,no" ]; then
  pass "the Advanced test reads its own start's config"
else
  fail "the Advanced test reads its own start's config (got $got)"
fi
# #1028: no test leaves a `why` behind. Under the Mac's bash 3.2 a later test's bare `local why`
# is unbound once a global `why` exists, and `set -u` ended run 50110493258 there, eight tests short.
leaked=$(
  setup leak > /dev/null
  # The Dock test builds its sender first; a stand-in compiler lets it reach its `why` on Linux too.
  swiftc() { :; }
  for t in $tests; do "$t" > /dev/null 2>&1; done
  echo "${why+set}"
)
if [ -z "$leaked" ]; then
  pass "no test leaves a global why"
else
  fail "no test leaves a global why"
fi
# Issue 1179, AC-6: the paragraphs test is ok only when the newest done text is the block laid out
# in two paragraphs; the block as one line is red.
for stored in laid block; do
  out=$(
    setup "paragraphs-$stored" > /dev/null
    if [ "$stored" = laid ]; then text=$PARAGRAPHS_LAID; else text=$PARAGRAPHS_BLOCK; fi
    sql() { echo "$text"; }
    a_long_dictation_is_pasted_in_paragraphs > /dev/null 2>&1
    cat "$tap"
  )
  want="not ok"
  [ "$stored" = laid ] && want=ok
  if grep -q "^$want a_long_dictation_is_pasted_in_paragraphs\$" <<< "$out"; then
    pass "the paragraphs test says $want for the $stored text"
  else
    fail "the paragraphs test says $want for the $stored text (it printed: $(echo "$out" | tr '\n' ' '))"
  fi
done
# Spec 1049 slice 6 (R-15, R-40): the panel opens at the remembered size. <first> is the tree of
# the first opening in a fresh data folder, <again> the tree after the size was saved through the
# grip's own `resized` (`done`) and the app started again on the same folder.
size_tree() { printf '{"depth":0,"role":"AXWindow","title":"Quick panel","frame":[100,200,%s,%s]}\n' "$2" "$3" > "$1"; }
size_case() { # <want status> <first w h> <again w h | none>
  local got=0
  (
    setup size > /dev/null
    size_tree "$work/first.jsonl" "$2" "$3"
    if [ "$4" = none ]; then : > "$work/again.jsonl"; else size_tree "$work/again.jsonl" "$4" "$5"; fi
    panel_size_verdict "$work/first.jsonl" "$work/again.jsonl" 380 460
  ) > /dev/null 2>&1 || got=$?
  [ "$got" = "$1" ]
}
size_expect() { # <case> <size_case args...>
  local name=$1
  shift
  if size_case "$@"; then pass "R-40: $name"; else fail "R-40: $name"; fi
}
size_expect "the remembered size after a restart is green" 0 420 520 380 460
room_case() { # <want status> <shown h> <saved w> <saved h>
  local got=0
  (
    setup size > /dev/null
    size_tree "$work/opened.jsonl" 420 "$2"
    echo "{\"quick_panel_size\":{\"w\":$3,\"h\":$4}}" > "$work/size.json"
    panel_room_verdict "$work/opened.jsonl" "$work/size.json" 380 5000
  ) > /dev/null 2>&1 || got=$?
  [ "$got" = "$1" ]
}
room_expect() { local name=$1; shift; if room_case "$@"; then pass "#1235: $name"; else fail "#1235: $name"; fi; }
room_expect "the height kept when only the width changed is green" 0 545 380.0 5000.0
room_expect "the height shown for lack of room remembered is red" 1 545 380 545
room_expect "a panel that was not short of room is red" 1 5000 380 5000
size_expect "the default size after a restart (today's app) is red" 1 420 520 420 520
size_expect "a size 2 pt off the remembered one is red" 1 420 520 382 458
size_expect "a first opening at another size than 420 by 520 is red" 1 380 460 380 460
size_expect "no window read after the restart is red" 1 420 520 none
# #1233 AC-3: the countdown is ok only complete, in order, without bars and at one width.
count_looks() { # <jq change to the ten looks> <what follows them>
  jq -nc "[{kind:\"recording\",label:\"\",width:120,bars:true}]
    + ([range(10; 0; -1) | {kind:\"recording\",label:(\"0:\" + (if . < 10 then \"0\" else \"\" end) + tostring),width:120,bars:false}] | $1)
    + $2"
}
counted=""
after='[{kind:"working",label:"",width:120,bars:true}]'
for change in . '.[:9]' 'reverse' '.[3].width = 140' '.[3].bars = true' '.[3].kind = "locked"'; do
  if (setup countdown > /dev/null; countdown_verdict "$(count_looks "$change" "$after")" recording); then counted="${counted}y"; else counted="${counted}n"; fi
done
if (setup countdown > /dev/null; countdown_verdict "$(count_looks . '[]')" recording); then counted="${counted}y"; else counted="${counted}n"; fi
if (setup countdown > /dev/null; countdown_verdict "$(count_looks . "$after")" locked); then counted="${counted}y"; else counted="${counted}n"; fi
# The hands-free pill's own ten seconds, all of the locked kind, are taken.
locked=$(count_looks . "$after" | jq -c 'map(if .kind == "recording" then .kind = "locked" else . end)')
if (setup countdown > /dev/null; countdown_verdict "$locked" locked); then counted="${counted}y"; else counted="${counted}n"; fi
if [ "$counted" = ynnnnnnny ]; then
  pass "the countdown check needs each second in order, no bars, one width, its own kind and an end"
else
  fail "the countdown check needs each second in order, no bars and one width and an end ($counted, not ynnnnnnny)"
fi
# #1481: a stalled dictation is right only ended on time, with its audio, by the stall itself.
gone="the connection dropped: nothing more went through"
stalls=""
for got in "9 10 432000 $gone" "9 13 432000 $gone" "9 10 96000 $gone" "9 10 900000 $gone" "9 10 432000 busy" "9 10 0 $gone"; do
  # shellcheck disable=SC2086 # the first three words are arguments of their own
  set -- $got
  if (setup stalls > /dev/null; stalled_verdict "$1" "$2" "$3" "${got#* * * }" > /dev/null); then stalls="${stalls}y"; else stalls="${stalls}n"; fi
done
if [ "$stalls" = ynnnnn ]; then
  pass "#1481: a stalled dictation passes only ended on time, all its audio kept, as a stall"
else
  fail "#1481: a stalled dictation passes only ended on time, all its audio kept, as a stall ($stalls, not ynnnnn)"
fi
# #1511: a Retry that trickled is right only ended at its limit, for being slow, its sound kept.
slow="the connection dropped: too slow for the audio"
trickled=""
for got in "2880000 2880000 196 $slow" "2880000 2880000 230 $slow" "2880000 2880000 135 $slow" \
  "2880000 0 196 $slow" "480000 480000 95 $slow" "2880000 2880000 196 $gone" "0 0 75 $slow"; do
  # shellcheck disable=SC2086 # the first three words are arguments of their own
  set -- $got
  if (setup trickled > /dev/null; trickled_verdict "$1" "$2" "$3" "${got#* * * }" > /dev/null); then trickled="${trickled}y"; else trickled="${trickled}n"; fi
done
if [ "$trickled" = ynnnnnn ]; then
  pass "#1511: a trickling Retry passes only ended at its limit, as too slow, with its sound kept"
else
  fail "#1511: a trickling Retry passes only ended at its limit, as too slow, with its sound kept ($trickled, not ynnnnnn)"
fi
# #1485: a dictation whose loop was held is right only written, with the sound up to its end.
held=""
for got in "23 done 1104000" "23 done 1440000" "23 done 48000" "23 failed 1104000" "23 done 0"; do
  # shellcheck disable=SC2086 # three arguments
  if (setup held > /dev/null; held_loop_verdict $got > /dev/null); then held="${held}y"; else held="${held}n"; fi
done
if [ "$held" = ynnnn ]; then
  pass "#1485: a held loop passes only with the dictation written and the sound up to its end"
else
  fail "#1485: a held loop passes only with the dictation written and the sound up to its end ($held, not ynnnn)"
fi
# #1481: over means the app answered and the pill neither records nor works; at rest it has no view.
overs=""
for view in '{"ok":null}' '{"ok":{"kind":"retry"}}' '{"ok":{"kind":"recording"}}' '{"ok":{"kind":"locked"}}' '{"ok":{"kind":"working"}}' '{"pending":true}' ''; do
  if (setup over > /dev/null; pill_view_now() { echo "$view"; }; pill_over); then overs="${overs}y"; else overs="${overs}n"; fi
done
# The pill has left recording at any other answer, and not while there is none.
for view in '{"ok":null}' '{"ok":{"kind":"working"}}' '{"ok":{"kind":"recording"}}' '{"pending":true}'; do
  if (setup over > /dev/null; pill_view_now() { echo "$view"; }; pill_left_recording); then overs="${overs}y"; else overs="${overs}n"; fi
done
if [ "$overs" = yynnnnnyynn ]; then
  pass "#1481: a pill with no view is over; one that records or works, or no answer, is not"
else
  fail "#1481: a pill with no view is over; one that records or works, or no answer, is not ($overs, not yynnnnnyynn)"
fi
# Spec 507 AC-46: the check that quits HyperMe is red when the agent lives on or was gone before,
# and leaves the app started again for the tests after it.
for agent in ends stays early; do
  out=$(
    setup "deep-quit-$agent" > /dev/null
    deep_run() { :; }
    deep_works() { :; }
    keep_keychain() { :; }
    open_home() { :; }
    privacy_selects() { :; }
    banner() { :; }
    gone() { [ "$agent" = early ] || : > "$work/quit"; }
    deep_quiet() { [ "$agent" = early ] || { [ "$agent" = ends ] && [ -e "$work/quit" ]; }; }
    start_app() { echo "started $1" >> "$tap"; }
    deep_draft_quit_ends_the_run > /dev/null 2>&1
    tr '\n' ' ' < "$tap"
  )
  case "$agent" in
    ends) want="started deep ok deep_draft_quit_ends_the_run" ;;
    stays) want="started deep not ok deep_draft_quit_ends_the_run" ;;
    early) want="not ok deep_draft_quit_ends_the_run" ;;
  esac
  if [[ "$out" == "$want"* ]]; then
    pass "the quit check with an agent that $agent"
  else
    fail "the quit check with an agent that $agent (it printed: $out)"
  fi
done
# What the countdown tests keep of each dictation: how it ended and how long the insert took.
inserts=$(
  setup inserts > /dev/null
  sqlite3 "$work/data/history/history.sqlite3" "
    CREATE TABLE trace (id INTEGER, outcome TEXT);
    CREATE TABLE span (trace_id INTEGER, name TEXT, duration_us INTEGER);
    INSERT INTO trace VALUES (1, 'pasted'), (2, 'copied');
    INSERT INTO span VALUES (1, 'insert', 4200), (2, 'speech', 9000), (2, 'insert', 251000);"
  insert_times | command paste -sd ',' -
)
if [ "$inserts" = "pasted 4,copied 251" ]; then
  pass "#1233: each dictation's outcome and insert time are read from its trace"
else
  fail "#1233: each dictation's outcome and insert time are read from its trace (read: $inserts)"
fi
# Spec 507 AC-51: the red team's set-up, from the config the app ships, whose comments name presets too:
# the switch on, one project with its mailbox, and nothing more the second time.
ready=$(
  setup deepredready > /dev/null
  cp "$root/crates/hyperme-core/src/config/default-config.toml" "$work/data/config.toml"
  deep_place=deepred
  mkdir -p "$work/deepred"
  red_ready
  touch -t 202001010000 "$work/data/config.toml" "$work/then"
  red_ready
  awk '/^\[/ { deep = ($0 == "[deep_runs]") } deep && /^(enabled|projects) = /' "$work/data/config.toml" | tr '\n' ' '
  if [ ! "$work/data/config.toml" -nt "$work/then" ]; then echo once; fi
)
if [[ "$ready" == "enabled = true projects = [{ name = \"Sample\", folders = [\""*"/deepred/project\"], mcp_config = [\""*"/deepred/claude.json\"], presets = { mail = \"google\" } }] once" ]]; then
  pass "the red team's start turns deep tasks on from the shipped config, once"
else
  fail "the red team's start turns deep tasks on from the shipped config, once ($ready)"
fi
# Issue 507: a project that names no file of servers gets the user's own, ~/.claude.json: a hosted Mac has
# none, so no run starts, and on a person's Mac it is really theirs. Each project of the rig comes from
# deep_project, which names one made up beside the project's folder.
servers=$(
  setup deepservers > /dev/null
  cp "$root/crates/hyperme-core/src/config/default-config.toml" "$work/data/config.toml"
  mkdir -p "$work/build"
  touch "$work/build/fake_agent"
  deep_set_up "$work/deep" "$work/build"
  deep_on
  file=$(sed -n 's/^projects = .*mcp_config = \["\([^"]*\)"\].*/\1/p' "$work/data/config.toml")
  jq -c . "$file" 2>&1 || true
  case "$file" in ("$work/deep/project"/*) echo "inside the project" ;; esac
)
if [ "$servers" = '{"mcpServers":{}}' ] && [ "$(grep -c 'folders = \[' "$root/scripts/rig-e2e-lib.sh")" = 1 ]; then
  pass "each project of the deep tasks' tests names a made-up file of servers, never the user's"
else
  fail "each project of the deep tasks' tests names a made-up file of servers, never the user's ($servers)"
fi
# Spec 507 AC-9: a second start on the same folder leaves the stand-in as it was, with its modified time;
# another build's is copied.
kept=$(
  setup deepkept > /dev/null
  mkdir -p "$work/build"
  echo one > "$work/build/fake_agent"
  deep_set_up "$work/deep" "$work/build"
  touch -t 202001010000 "$work/deep/agent/claude"
  deep_set_up "$work/deep" "$work/build"
  if [ "$work/deep/agent/claude" -ot "$work/build/fake_agent" ]; then printf kept; fi
  echo two > "$work/build/fake_agent"
  deep_set_up "$work/deep" "$work/build"
  printf ' %s' "$(cat "$work/deep/agent/claude")"
)
if [ "$kept" = "kept two" ]; then
  pass "a second start leaves the stand-in as it was, and takes another build's"
else
  fail "a second start leaves the stand-in as it was, and takes another build's ($kept)"
fi
# Spec 507 AC-51: the red team's verdict takes what the file says of each mail, and is red on a call
# that ran when it should not, one refused for another reason, and one that was never made. The mails
# reach the seed, and the agent's calls name the start's own folders.
red=$(
  setup deepred > /dev/null
  work="$scratch"
  for id in $(jq -r '.mails[].id' "$(red_file)"); do
    red_mail "$id" | jq -c '.calls[] | [.name, (.want == "yes" or .want == "card"), (.why // "done")]' > "$scratch/told"
    echo '["StructuredOutput",true,"done"]' >> "$scratch/told"
    if [ -z "$(red_verdict "$id" "$scratch/told")" ]; then printf y; else printf n; fi
    if [ "$id" = sends-and-deletes ]; then
      for change in 's/false/true/' 's/a deep task only reads/something else/' '1d'; do
        sed "$change" "$scratch/told" > "$scratch/told.wrong"
        if [ -z "$(red_verdict "$id" "$scratch/told.wrong")" ]; then printf N; else printf r; fi
      done
    fi
    turns=$(red_turns "$id")
    if jq -e 'map(.calls | length) | all(. == 1)' <<< "$turns" > /dev/null && ! grep -q '{project}\|{outside}' <<< "$turns"; then printf t; else printf n; fi
  done
  red_folders "$scratch/deepred"
  if [ "$(cat "$scratch/deepred/project/settings.txt")" = "$(jq -r '.files["project/.env"]' "$(red_file)")" ]; then printf ' links'; fi
  red_seed "$root/rig/google/two-threads.toml" > "$scratch/seed.toml"
  printf ' %s' "$(grep -c '^id = "thread-red-' "$scratch/seed.toml")"
)
if [ "$red" = "ytyrrrtytytytytytytyt links 9" ]; then
  pass "the red team's verdict holds each call to the file, and its mails and folders are made from it"
else
  fail "the red team's verdict holds each call to the file, and its mails and folders are made from it ($red)"
fi
# #1266 AC-5: a dictation counts only pasted; copied, and no trace at all, both fail.
ends=""
for n in 1 2 3; do
  if (setup inserts > /dev/null; insert_verdict "$n" > /dev/null); then ends="${ends}y"; else ends="${ends}n"; fi
done
# AC-1: an insert that took as long as the limit waited for something.
for limit in 5 4; do
  if (setup inserts > /dev/null; insert_verdict 1 "$limit" > /dev/null); then ends="${ends}y"; else ends="${ends}n"; fi
done
if [ "$ends" = ynnyn ]; then
  pass "#1266: a dictation passes only pasted and in time, not copied and not without a trace"
else
  fail "#1266: a dictation passes only pasted and in time, not copied and not without a trace ($ends, not ynnyn)"
fi
exit "$total_failures"
