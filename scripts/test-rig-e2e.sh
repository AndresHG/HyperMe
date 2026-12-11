#!/bin/bash
# shellcheck disable=SC2034,SC2329 # variables and stand-ins read by the sourced file
# Spec 671 AC-28: the end-to-end run's decision logic, offline, with stand-ins for the driver
# and the app (verifier of PR 934). scripts/rig-e2e-lib.sh is sourced as scripts/rig-e2e.sh
# sources it, nothing is started, and every wait's step is 0:
#   - a wait that never succeeds fails;
#   - each test, against an app that shows nothing, prints `not ok` and never `ok`;
#   - a test prints `ok` when what it reads is there, and not when only half of it is;
#   - M-9's store check reads the question and title without the name;
#   - a run that did not report each listed test exactly once is red, and a run with none too.
#
#   bash scripts/test-rig-e2e.sh
set -u

root=$(cd "$(dirname "$0")/.." && pwd -P)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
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

for t in a_dictation_reaches_history home_opens_once a_setting_reaches_the_config \
  a_typed_question_reaches_chat restart_quits_a_test_copy; do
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
if [ "$got" = "5 0 1 0 1" ]; then
  pass "a run is red unless each listed test reported exactly once, and red with none"
else
  fail "a run is red unless each listed test reported exactly once, and red with none (none, all, one twice, one not ok, one missing: $got, not 5 0 1 0 1)"
fi

exit "$total_failures"
