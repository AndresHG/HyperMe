#!/bin/bash
# shellcheck disable=SC2034 # variables read by the sourced libraries
# Spec 671 AC-29, AC-30 (slice 8a): the live job's decisions, offline. scripts/rig-live-lib.sh
# is sourced as scripts/rig-live.sh sources it, with made-up fixture logs, counts and reports;
# nothing is started, nothing posts input, no network. Each case names the criterion it holds:
#   - AC-29: a check of rig/live-checks.txt missing from the report, reported twice or `not ok`
#     is red, an empty list is red, and fewer than 20 dictations traced, or a count that could
#     not be read, is red;
#   - AC-30: focus is held only when every expected moment has its state line (a timeout is never
#     a pass), each in front, key, in the text field and, for a gesture, with the selection it had;
#     a moment the fixture lost the front while watched is red; nothing expected is red;
#     the paste lands only when each dictation is in the field and the clipboard came back;
#     the secure field is silent only when the press was seen and nothing was recorded.
#
#   bash scripts/test-rig-live.sh
set -u
# Nothing here reaches this Mac's windows, clipboard, keys or other apps.
# shellcheck source=scripts/offline-guard.sh
. "$(dirname "$0")/offline-guard.sh"

root=$(cd "$(dirname "$0")/.." && pwd -P)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch" "$offline_dir"' EXIT
total=0
pass() { echo "ok $1"; }
fail() {
  echo "not ok $1"
  total=$((total + 1))
}
# expect <0|1> <case> <cmd...>: the command's status is 0 (holds) or not (red).
expect() {
  local want=$1 name=$2
  shift 2
  if (cd "$scratch" && "$@") > "$scratch/out" 2>&1; then got=0; else got=1; fi
  if [ "$got" = "$want" ]; then
    pass "$name"
  else
    fail "$name (status $got; it said: $(tr '\n' ' ' < "$scratch/out" | head -c 300))"
  fi
}

# The cases' checks are made up, so by default nothing awaits a slice; the awaiting cases name
# their own list (spec 1049, slice 1).
printf '# nothing awaits\n' > "$scratch/awaiting-none.txt"
export RIG_AWAITING="$scratch/awaiting-none.txt"
# A fresh report and the two libraries, as scripts/rig-live.sh has them.
setup() {
  tap="$scratch/live.tap"
  echo "# live" > "$tap"
  RIG_E2E_TICK=0
  # shellcheck source=scripts/rig-e2e-lib.sh
  . "$root/scripts/rig-e2e-lib.sh"
  # shellcheck source=scripts/rig-live-lib.sh
  . "$root/scripts/rig-live-lib.sh"
  # shellcheck source=scripts/sample-lib.sh
  . "$root/scripts/sample-lib.sh"
  # shellcheck source=scripts/rig-live-meetings.sh
  . "$root/scripts/rig-live-meetings.sh"
}
setup

# --- AC-29: the list of checks, and what ran ---------------------------------------------------

printf '# made-up list\n\nlive::one\nlive::two\n' > "$scratch/checks.txt"
verdict_of() { # <report lines...>: a report with these lines, then the verdict
  tap="$scratch/v.tap"
  echo "# live" > "$tap"
  for l in "$@"; do echo "$l" >> "$tap"; done
  failures=0
  live_verdict "$scratch/checks.txt" > /dev/null
}
expect 0 "AC-29: every listed check reported ok once is green" verdict_of "ok one" "ok two"
expect 1 "AC-29: a listed check missing from the report is red" verdict_of "ok one"
expect 1 "AC-29: a check reported twice is red" verdict_of "ok one" "ok two" "ok two"
expect 1 "AC-29: a check reported not ok is red" verdict_of "ok one" "not ok two"
expect 1 "AC-29: a report with no check at all is red" verdict_of
printf '# nothing listed\n\n' > "$scratch/empty.txt"
printf 'live::one\nlive::two\nlive::three\n' > "$scratch/checks3.txt"
empty_list() {
  tap="$scratch/e.tap"
  printf '# live\nok one\n' > "$tap"
  failures=0
  live_verdict "$scratch/empty.txt" > /dev/null
}
expect 1 "AC-29: a list of zero checks is red" empty_list
missing_list() {
  failures=0
  live_verdict "$scratch/no-such-list.txt" > /dev/null
}
expect 1 "AC-29: a list that cannot be read is red" missing_list
names_in_repo() {
  [ "$(live_names "$root/rig/live-checks.txt" | grep -c .)" -ge 5 ] \
    && live_names "$root/rig/live-checks.txt" | grep -qx focus_stays \
    && live_names "$root/rig/live-checks.txt" | grep -qx paste_lands \
    && live_names "$root/rig/live-checks.txt" | grep -qx secure_field_is_silent \
    && live_names "$root/rig/live-checks.txt" | grep -qx dictations_traced
}
expect 0 "AC-29, AC-30: the repository's list names the criteria's checks" names_in_repo

expect 0 "AC-29: 20 dictations traced is enough" traced_verdict 20
expect 0 "AC-29: 23 dictations traced is enough" traced_verdict 23
expect 1 "AC-29: 19 dictations traced is red" traced_verdict 19
expect 1 "AC-29: a count that could not be read is red" traced_verdict ""
expect 1 "AC-29: a count that is not a number is red" traced_verdict "Error: no such table"

# --- AC-30: focus ------------------------------------------------------------------------------

pid=4242
state() { # tag active key front responder sel
  echo "state $1 active=$2 key=$3 front=$4 responder=$5 sel=$6 text=40 secure=0"
}
good_log() {
  {
    echo "ready pid=$pid window=7 field=40,50,320,28 secure=40,90,320,28"
    echo "inactive"
    echo "active"
    echo "mark watch"
    state bubble_shown 1 1 $pid text 14,0
    state dictation-1 1 1 $pid text 54,0
    state click 1 1 $pid text 54,0
    echo "mark unwatch"
    echo "inactive"
    echo "active"
    echo "mark watch"
    state card_shown 1 1 $pid text 54,0
    echo "mark unwatch"
  } > "$scratch/fixture.log"
  printf 'bubble_shown 14,0\ndictation-1 -\nclick 54,0\ncard_shown 54,0\n' > "$scratch/expect.txt"
}
focus() { focus_verdict "$scratch/fixture.log" "$scratch/expect.txt" "$pid"; }

# before_click <line>: puts a line just before the click's state line (sed's \n differs on BSD).
before_click() {
  awk -v l="$1" '/^state click / { print l } { print }' "$scratch/fixture.log" > "$scratch/f.tmp"
  mv "$scratch/f.tmp" "$scratch/fixture.log"
}

good_log
# The good log loses the front twice, both while not watched (the app's own starts).
expect 0 "AC-30: every moment in front, key, in the field, selection held, is green; losing the front while not watched is not a fault" focus

good_log
sed -i.bak '/^state click /d' "$scratch/fixture.log"
timed_out() { ! focus > "$scratch/why" && grep -q '^click: 0 state lines, not one' "$scratch/why"; }
expect 0 "AC-30: a moment with no state line (a timeout) is red, never a pass, and says so" timed_out
good_log
sed -i.bak 's/^state click active=1/state click active=0/' "$scratch/fixture.log"
expect 1 "AC-30: the fixture not active after a click is red" focus
good_log
sed -i.bak 's/^state click active=1 key=1/state click active=1 key=0/' "$scratch/fixture.log"
expect 1 "AC-30: the fixture's window not key is red" focus
good_log
sed -i.bak "s/^state click active=1 key=1 front=$pid/state click active=1 key=1 front=99/" "$scratch/fixture.log"
expect 1 "AC-30: another app in front is red" focus
good_log
sed -i.bak 's/^state click \(.*\) responder=text/state click \1 responder=none/' "$scratch/fixture.log"
expect 1 "AC-30: the text field no longer the first responder is red" focus
good_log
sed -i.bak 's/^state click \(.*\) sel=54,0/state click \1 sel=0,54/' "$scratch/fixture.log"
expect 1 "AC-30: a gesture that changed the selection is red" focus
good_log
sed -i.bak 's/^state dictation-1 \(.*\) sel=54,0/state dictation-1 \1 sel=98,0/' "$scratch/fixture.log"
expect 0 "AC-30: a dictation moves the caret by its text, and that is not a lost selection" focus
good_log
before_click inactive
expect 1 "AC-30: losing the front while watched, even when it came back, is red" focus
good_log
before_click unkey
expect 1 "AC-30: the window losing key while watched is red" focus
good_log
printf 'state bubble_shown active=1 key=1 front=4242 responder=text sel=14,0 text=40 secure=0\n' >> "$scratch/fixture.log"
expect 1 "AC-30: a moment reported twice is red" focus
good_log
: > "$scratch/expect.txt"
expect 1 "AC-30: nothing expected is red (a check of nothing is not a pass)" focus
good_log
: > "$scratch/fixture.log"
expect 1 "AC-30: an empty fixture log is red" focus

# A state that comes after the 5 s wait describes a later moment: red, even once it is there.
late() {
  flog="$scratch/late.log"
  expect="$scratch/late-expect.txt"
  : > "$flog"
  : > "$expect"
  fx() { :; }
  moment click 54,0 > /dev/null
  state click 1 1 $pid text 54,0 >> "$flog"
  focus_verdict "$flog" "$expect" "$pid"
}
expect 1 "AC-30: a state written after the moment's wait timed out is red" late
on_time() {
  flog="$scratch/ontime.log"
  expect="$scratch/ontime-expect.txt"
  : > "$expect"
  state click 1 1 $pid text 54,0 > "$flog"
  fx() { :; }
  moment click 54,0 > /dev/null
  focus_verdict "$flog" "$expect" "$pid"
}
expect 0 "AC-30: a state written in time is judged" on_time

# --- AC-30: the paste --------------------------------------------------------------------------

cleaned="Remind me to water the plants on Friday."
printf 'Dictate here: %s %s' "$cleaned" "$cleaned" > "$scratch/value.txt"
paste_check() { paste_verdict "$scratch/value.txt" "$cleaned" "$1" "$2" "$3"; }
expect 0 "AC-30: each dictation in the field and the clipboard back is green" paste_check 2 "rig marker" "rig marker"
expect 1 "AC-30: a dictation missing from the field is red" paste_check 3 "rig marker" "rig marker"
expect 1 "AC-30: more pastes than dictations is red" paste_check 1 "rig marker" "rig marker"
expect 1 "AC-30: a clipboard that did not come back is red" paste_check 2 "rig marker" "$cleaned"
expect 1 "AC-30: a clipboard that could not be read is red" paste_check 2 "" ""
expect 1 "AC-30: no dictation at all is red" paste_check 0 "rig marker" "rig marker"
rm -f "$scratch/value.txt"
expect 1 "AC-30: a field that could not be read is red" paste_check 2 "rig marker" "rig marker"

# --- AC-30: the secure field -------------------------------------------------------------------

expect 0 "AC-30: the press seen, nothing in the field, nothing recorded is green" secure_verdict 1 0 20 20
expect 1 "AC-30: the press never seen is red (not run is not silent)" secure_verdict 0 0 20 20
expect 1 "AC-30: text in the secure field is red" secure_verdict 1 3 20 20
expect 1 "AC-30: a dictation recorded from the secure field is red" secure_verdict 1 0 20 21
expect 1 "AC-30: a secure field that could not be read is red" secure_verdict 1 "" 20 20
expect 1 "AC-30: a history count that could not be read is red" secure_verdict 1 0 20 ""

# --- The bubble's place, for the gestures --------------------------------------------------------

printf '1\t77\tHyperMe\t0\t1\t0\t0\t800\t600\tHome\n2\t77\tHyperMe\t25\t1\t652\t880\t96\t96\t\n3\t88\tOther\t25\t1\t10\t10\t96\t96\t\n' > "$scratch/windows.tsv"
centre_is() { [ "$(bubble_centre "$scratch/windows.tsv" "$1")" = "$2" ]; }
expect 0 "the bubble is the app's small square window above normal ones; its centre" centre_is 77 "700 928"
expect 1 "another app's square window is never taken for the bubble" bubble_centre "$scratch/windows.tsv" 99
printf '2\t77\tHyperMe\t25\t0\t652\t880\t96\t96\t\n' > "$scratch/windows.tsv"
expect 1 "a bubble off screen is no bubble (no click is posted)" bubble_centre "$scratch/windows.tsv" 77
printf '2\t77\tHyperMe\t25\t1\t652\t880\t96\t96\t\n4\t77\tHyperMe\t25\t1\t10\t10\t96\t96\t\n' > "$scratch/windows.tsv"
expect 1 "two candidates are no bubble (no click is posted at a guess)" bubble_centre "$scratch/windows.tsv" 77

printf '2\t77\tHyperMe\t25\t1\t652\t880\t96\t96\t\n4\t77\tHyperMe\t25\t?\t10\t10\t96\t96\t\n' > "$scratch/windows.tsv"
expect 1 "#1364: nor with one of them come or gone as the list was read" bubble_centre "$scratch/windows.tsv" 77
tail -1 "$scratch/windows.tsv" > "$scratch/first.tsv"
status_of_centre() { bubble_centre "$scratch/first.tsv" 77; [ $? = 2 ]; }
expect 0 "#1364: a bubble that came or went is not hidden: status 2" status_of_centre

# #1221: a click on Hyper goes where Hyper is at rest, read twice: the same centre in both lists.
printf '2\t77\tHyperMe\t19\t1\t464\t600\t96\t96\t\n' > "$scratch/first.tsv"
cp "$scratch/first.tsv" "$scratch/second.tsv"
still_is() { [ "$(bubble_still "$scratch/first.tsv" "$scratch/second.tsv" 77)" = "$1" ]; }
expect 0 "#1221: Hyper in the same place in both lists is at rest; its centre" still_is "512 648"
printf '2\t77\tHyperMe\t19\t1\t464\t670\t96\t96\t\n' > "$scratch/second.tsv"
expect 1 "#1221: Hyper moved between the lists is not at rest (no click at the old place)" bubble_still "$scratch/first.tsv" "$scratch/second.tsv" 77
printf '2\t77\tHyperMe\t19\t0\t464\t600\t96\t96\t\n' > "$scratch/second.tsv"
expect 1 "#1221: Hyper gone from the screen in the second list is not at rest" bubble_still "$scratch/first.tsv" "$scratch/second.tsv" 77

# --- The live workflow's rules (the plan's T-7: cost cap, secrets, triggers) ----------------------

wf="$root/.github/workflows/live.yml"
# A red check of run 2h can only be read from its trees, frames, notes and cursor, on either try.
panel6_kept() { # <workflow>
  local try kind
  for try in live live-retry; do
    for kind in jsonl json tsv txt state png; do
      grep -qxF "            \${{ runner.temp }}/$try/panel6/*/*.$kind" "$1" || return 1
    done
  done
}
expect 0 "spec 1049: live.yml keeps run 2h's evidence on both tries" panel6_kept "$wf"
# The triggers: the top-level keys of its `on:` block.
triggers() { awk '/^on:/ { on = 1; next } on && /^[^ #]/ { exit } on && /^  [a-z_]+:/ { sub(/^  /, ""); sub(/:.*/, ""); print }' "$1"; }
only_by_hand() {
  local t
  t=$(triggers "$1" | tr '\n' ' ')
  [ -n "$t" ] || return 1
  for x in $t; do
    case $x in workflow_dispatch | schedule) ;; *) echo "trigger $x"; return 1 ;; esac
  done
}
no_secret() { ! grep -nE 'secrets\.|_KEY|_TOKEN' "$1"; }
read_only() { grep -qE '^  contents: read$' "$1" && ! grep -nE ':[[:space:]]*write' "$1"; }
no_credentials() {
  [ "$(grep -c 'uses: actions/checkout@' "$1")" -ge 1 ] \
    && [ "$(grep -c 'uses: actions/checkout@' "$1")" = "$(grep -c 'persist-credentials: false' "$1")" ]
}
bounded() { grep -qE '^    timeout-minutes: [0-9]+$' "$1"; }
own_group() { grep -qE '^  group: live-rig$' "$1"; }
expect 0 "the live workflow starts only by hand or on its schedule, never on a pull request" only_by_hand "$wf"
expect 0 "the live workflow names no secret, key or token (its cost cap is 0 USD)" no_secret "$wf"
expect 0 "the live workflow reads the repository and writes nothing" read_only "$wf"
expect 0 "the live workflow keeps no credentials after checkout" no_credentials "$wf"
expect 0 "the live workflow has a timeout" bounded "$wf"
expect 0 "the live workflow has a concurrency group of its own, apart from e2e-<pull request>" own_group "$wf"
# What a part runs, retries and judges, and that only a hand start leaves the soak out, is held by
# scripts/test-rig-live-parts.sh.
# The rules themselves catch what they are for, on made-up workflows.
printf 'on:\n  pull_request:\n  workflow_dispatch:\npermissions:\n  contents: read\n' > "$scratch/pr.yml"
expect 1 "a workflow started by pull requests is caught" only_by_hand "$scratch/pr.yml"
printf 'on:\npermissions:\n  contents: read\n' > "$scratch/none.yml"
expect 1 "a workflow with no trigger is caught" only_by_hand "$scratch/none.yml"
# shellcheck disable=SC2016 # a workflow's expression, written as is
printf 'env:\n  K: ${{ secrets.OPENAI }}\n' > "$scratch/secret.yml"
expect 1 "a workflow that names a secret is caught" no_secret "$scratch/secret.yml"
printf 'permissions:\n  contents: read\n  issues: write\n' > "$scratch/write.yml"
expect 1 "a workflow that may write is caught" read_only "$scratch/write.yml"
printf '      - uses: actions/checkout@v4\n' > "$scratch/creds.yml"
expect 1 "a checkout that keeps its credentials is caught" no_credentials "$scratch/creds.yml"

# AC-32: live-report.yml alone writes, and only issues: it starts when a "Live rig" run finishes,
# acts on scheduled runs of master only, never checks out a pull request, and keeps no credentials.
rwf="$root/.github/workflows/live-report.yml"
report_rules() { # <workflow>
  [ "$(triggers "$1" | tr '\n' ' ')" = "workflow_run " ] || { echo "triggers: $(triggers "$1")"; return 1; }
  grep -qx '    workflows: \[Live rig\]' "$1" || { echo "not on Live rig"; return 1; }
  [ "$(grep -E ':[[:space:]]*write' "$1")" = "  issues: write" ] || { echo "writes more than issues"; return 1; }
  grep -qx "      github.event.workflow_run.head_branch == 'master' &&" "$1" || { echo "not master only"; return 1; }
  grep -qx "      github.event.workflow_run.event == 'schedule' &&" "$1" || { echo "not scheduled runs only"; return 1; }
  grep -qx "      github.event.workflow_run.head_repository.full_name == github.repository" "$1" || { echo "a fork's run"; return 1; }
  ! grep -nE 'secrets\.|ref:|head_sha' "$1" || return 1
  no_credentials "$1" && bounded "$1"
}
expect 0 "AC-32: live-report.yml writes issues only, for scheduled runs of master, with no secret" report_rules "$rwf"
sed 's/  issues: write/  issues: write\n  contents: write/' "$rwf" | sed 's/\\n/\n/' > "$scratch/r1.yml"
expect 1 "AC-32: a report workflow that may write contents is caught" report_rules "$scratch/r1.yml"
grep -v "workflow_run.event == 'schedule'" "$rwf" > "$scratch/r2.yml"
expect 1 "AC-32: a report workflow that acts on hand-started runs is caught" report_rules "$scratch/r2.yml"
# shellcheck disable=SC2016 # written as is
sed 's|          persist-credentials: false|          ref: ${{ github.event.workflow_run.head_sha }}|' "$rwf" > "$scratch/r3.yml"
expect 1 "AC-32: a report workflow that checks out the run's commit is caught" report_rules "$scratch/r3.yml"

# --- AC-30: what a press into the secure field may leave in the store -----------------------------

if command -v sqlite3 > /dev/null; then
  store() { # <rows sql>: a run's store with the dictations and trace tables and those rows
    work="$scratch/store-$RANDOM"
    mkdir -p "$work/data/history"
    sqlite3 "$work/data/history/history.sqlite3" "CREATE TABLE dictations (id INTEGER PRIMARY KEY, text TEXT, state TEXT);
      CREATE TABLE trace (id INTEGER PRIMARY KEY, history_id INTEGER); $1"
  }
  counts_unfinished() {
    store "INSERT INTO dictations (text, state) VALUES ('x', 'done');"
    local before after
    before=$(recorded_count)
    sqlite3 "$work/data/history/history.sqlite3" "INSERT INTO dictations (text, state) VALUES (NULL, 'recording')"
    after=$(recorded_count)
    ! secure_verdict 1 0 "$before" "$after" > /dev/null
  }
  expect 0 "AC-30: a recording from the secure field that never finished is seen, and red" counts_unfinished
  counts_traces() {
    store ""
    local before after
    before=$(recorded_count)
    sqlite3 "$work/data/history/history.sqlite3" "INSERT INTO trace (history_id) VALUES (NULL)"
    after=$(recorded_count)
    ! secure_verdict 1 0 "$before" "$after" > /dev/null
  }
  expect 0 "AC-30: a trace left by a press into the secure field is red" counts_traces
  unreadable() {
    work="$scratch/no-store"
    [ -z "$(recorded_count)" ]
  }
  expect 0 "AC-30: a store that cannot be read gives no count (never a pass)" unreadable
else
  fail "AC-30: the secure field's store counts (not run: no sqlite3)"
fi

# --- AC-29: the report's last line ----------------------------------------------------------------

closed_with() { # <list>: the exit line a run with every check ok writes for that list
  tap="$scratch/close.tap"
  printf '# live\nok one\nok two\n' > "$tap"
  failures=0
  live_close "$1" > /dev/null
  tail -1 "$tap"
}
exit_line() { [ "$(closed_with "$1")" = "$2" ]; }
expect 0 "AC-29: a run of an empty list ends its report '# exit 1', never 0" exit_line "$scratch/empty.txt" "# exit 1"
expect 0 "AC-29: a run of an unreadable list ends its report '# exit 1'" exit_line "$scratch/no-such-list.txt" "# exit 1"
expect 0 "AC-29: a run with a check missing ends its report non-zero" exit_line "$scratch/checks3.txt" "# exit 1"
expect 0 "AC-29: a run with every listed check ok ends its report '# exit 0'" exit_line "$scratch/checks.txt" "# exit 0"

# Issue 960: every event the gesture helper posts has its modifier flags set on the line before,
# to none or to written-out masks (#1028's ⌘Tab, #1493's ⇧⌥Space), so a modifier left in the HID system state
# (the app's own ⌘V) never rides on a key or a click. Read from the source, which this Linux job cannot build.
bare_posts() { # <swift file>: each post has `<same event>.flags = []` (or `= .maskX`, `= [.maskX, .maskY]`) alone on the line before
  awk '/^[[:space:]]*\/\// { prev = $0; next }
       /\.post[[:space:]]*\(|postToPid|CGEventPost|tapPostEvent/ {
         n++
         recv = $0; sub(/^[[:space:]]*/, "", recv); sub(/\??\.post.*/, "", recv)
         want = "^[[:space:]]*" recv "\\??\\.flags = (\\[\\]|\\.mask[A-Za-z]+|\\[\\.mask[A-Za-z]+(, \\.mask[A-Za-z]+)*\\])$"
         if (recv !~ /^[A-Za-z_][A-Za-z0-9_]*$/ || prev !~ want) bad++
       }
       { prev = $0 }
       END { exit !(n > 0 && bad == 0) }' "$1"
}
here="$(cd "$(dirname "$0")/.." && pwd -P)"
expect 0 "issue 960: every event the gesture helper posts carries no modifier" bare_posts "$here/rig/fixture/Gesture.swift"
expect 0 "issue 960: every event the probe posts carries no modifier" bare_posts "$here/rig/probe/Probe.swift"
# #1221: macOS refuses an event whose sender has ended by the time it handles it, so the helper stays
# after each press and release until the button reads that way. rig/fixture/test-button-wait.sh holds
# how it waits (on a Mac); this holds that every press and release goes through it, with the real button.
stays_for_button() { # <swift file>
  awk '/^[[:space:]]*\/\// { next }
       /^func post\(/ { inpost = 1 } inpost && /event\?\.post\(/ { sent = 1 }
       inpost && sent && $0 == "    stayFor(event?.type)" { post = 1 } /^}/ { inpost = 0 }
       want != "" { if ($0 == "    stayFor(" want ")") drag++; want = "" }
       /^    send\(\.leftMouse(Down|Up),/ { want = $0; sub(/^    send\(/, "", want); sub(/,.*/, "", want) }
       reading && index($0, "[CGEventSourceStateID.hidSystemState, .combinedSessionState].allSatisfy { CGEventSource.buttonState($0, button: .left) == down }") { real++ }
       { reading = ($0 == "func buttonReads(_ down: Bool) -> Bool {") }
       index($0, "reads: (Bool) -> Bool = buttonReads,") { real++ }
       index($0, "clock: () -> Double = { Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW)) / 1e6 },") { real++ }
       { last = $0 }
       END { exit !(post && drag == 2 && real == 3 && last == "exit(status())") }' "$1"
}
expect 0 "#1221: the gesture helper stays for each press and release" stays_for_button "$here/rig/fixture/Gesture.swift"
for gone in 'stayFor(event?.type)' 'stayFor(.leftMouseDown)' 'stayFor(.leftMouseUp)' '.allSatisfy' '= buttonReads,' 'exit(status())'; do
  grep -vF "$gone" "$here/rig/fixture/Gesture.swift" > "$scratch/no-wait.swift" || true
  expect 1 "#1221: the helper without \`$gone\` is caught" stays_for_button "$scratch/no-wait.swift"
done
early_wait() { awk '/^    stayFor\(event\?\.type\)$/ { next } /^    event\?\.post\(/ { print "    stayFor(event?.type)" } { print }' "$1"; }
early_wait "$here/rig/fixture/Gesture.swift" > "$scratch/no-wait.swift"
expect 1 "#1221: a helper that waits before it posts is caught" stays_for_button "$scratch/no-wait.swift"
awk '{ print } /^func buttonReads/ { print "    return true" }' "$here/rig/fixture/Gesture.swift" > "$scratch/no-wait.swift"
expect 1 "#1221: a helper that never reads the button is caught" stays_for_button "$scratch/no-wait.swift"
sed 's|(CLOCK_UPTIME_RAW)) / 1e6|(CLOCK_UPTIME_RAW))|' "$here/rig/fixture/Gesture.swift" > "$scratch/no-wait.swift"
expect 1 "#1221: a helper whose 2 s are not 2 s is caught" stays_for_button "$scratch/no-wait.swift"
refused() { printf '%b' "$1" > "$scratch/g.swift"; ! bare_posts "$scratch/g.swift"; }
expect 0 "issue 960: a post with no flags line before it is refused" refused 'event.flags = []\nevent.post(tap: at)\nevent.post(tap: at)\n'
expect 0 "issue 960: a flags line in a comment does not count" refused '// event.flags = []\nevent.post(tap: at)\n'
expect 0 "issue 960: the flags of another event do not count" refused 'other.flags = []\nevent.post(tap: at)\n'
expect 0 "#1028: flags taken from a variable are refused" refused 'event.flags = flags\nevent.post(tap: at)\n'
written() { printf '%b' "$1" > "$scratch/g.swift"; bare_posts "$scratch/g.swift"; }
expect 0 "#1028: a written-out mask is allowed" written 'tab.flags = .maskCommand\ntab.post(tap: at)\n'
expect 0 "issue 960: a post written another way is counted" refused 'event.flags = []\nevent.post(tap: at)\nCGEventPost(at, e)\n'
expect 0 "#1493: written-out masks are allowed" written 'event.flags = [.maskShift, .maskAlternate]\nevent.post(tap: at)\n'
expect 0 "#1493: a variable among the masks is refused" refused 'event.flags = [.maskShift, held]\nevent.post(tap: at)\n'
# --- AC-8b-1: the soak -------------------------------------------------------------------------
# soak_verdict <traced> <KiB at the 5th> <KiB at the 30th> <crash files>: 0 ok, 1 red, 3 not
# measured (never green).
status_is() { # <status> <case> <cmd...>
  local want=$1 name=$2 got
  shift 2
  (cd "$scratch" && "$@") > "$scratch/out" 2>&1
  got=$?
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (status $got; it said: $(tr '\n' ' ' < "$scratch/out" | head -c 300))"; fi
}
status_is 0 "AC-8b-1: 30 traced, 5 MB grown exactly, no crash file is green" soak_verdict 30 200000 205120 0
status_is 1 "AC-8b-1: growth over 5 MB is red" soak_verdict 30 200000 205121 0
status_is 1 "AC-8b-1: a crash file is red" soak_verdict 30 200000 200000 1
status_is 1 "AC-8b-1: a crash file is red even when too few dictations were traced" soak_verdict 12 "" "" 2
status_is 3 "AC-8b-1: 29 traced is not measured" soak_verdict 29 200000 200000 0
status_is 3 "AC-8b-1: a traced count that could not be read is not measured" soak_verdict "Error: no such table" 200000 200000 0
status_is 3 "AC-8b-1: a reading at the 5th it could not take is not measured" soak_verdict 30 "" 200000 0
status_is 3 "AC-8b-1: a reading at the 30th it could not take is not measured" soak_verdict 30 200000 "" 0
status_is 3 "AC-8b-1: crash files that could not be counted are not measured" soak_verdict 30 200000 200000 ""
status_is 0 "AC-8b-1: memory that shrank is green" soak_verdict 30 205000 200000 0

# The soak's line in the report: `ok soak`, `not ok soak`, or `ok soak # SKIP not measured: …`.
soak_line_is() { # <status> <expected line>
  tap="$scratch/s.tap"
  echo "# live" > "$tap"
  failures=0
  report_measured soak "$1" "not measured: why" > /dev/null
  [ "$(sed -n 2p "$tap")" = "$2" ]
}
expect 0 "AC-8b-1: a green soak reports ok" soak_line_is 0 "ok soak"
expect 0 "AC-8b-1: a red soak reports not ok" soak_line_is 1 "not ok soak"
expect 0 "AC-8b-1: a soak not measured reports a SKIP the ledger reads as not run" soak_line_is 3 "ok soak # SKIP not measured: why"

# AC-29 with AC-8b-1: a check reported as not measured is reported once, and never green.
printf 'live::one\nlive::soak\n' > "$scratch/checks-soak.txt"
soak_run() { # <report lines...>
  tap="$scratch/v.tap"
  echo "# live" > "$tap"
  for l in "$@"; do echo "$l" >> "$tap"; done
  failures=0
  live_verdict "$scratch/checks-soak.txt" > /dev/null
}
expect 0 "AC-8b-1: every check ok, the soak too, is green" soak_run "ok one" "ok soak"
expect 1 "AC-8b-1: a soak not measured is never green" soak_run "ok one" "ok soak # SKIP not measured: 12 traced"
skip_counted() { soak_run "ok one" "ok soak # SKIP not measured: x"; ! grep -q "reported 0 times" "$scratch/v.tap"; }
expect 0 "AC-8b-1: a soak not measured counts as reported, once" skip_counted
soak_exit() { tap="$scratch/e.tap"; echo "# live" > "$tap"; echo "ok one" >> "$tap"; failures=0; report_measured soak 3 "not measured: x" > /dev/null; live_close "$scratch/checks-soak.txt" > /dev/null; [ "$(tail -1 "$tap")" = "# exit 1" ]; }
expect 0 "AC-8b-1: a run whose soak was not measured ends its report non-zero" soak_exit
# Issue 1156: a run started with --no-soak was not asked for the soak, idle or budgets. Its exit
# line leaves those three out, as the workflow's verdict does (judged_quarantine), so the ledger
# reads its checks as they ran; the three stay `# SKIP` (not run, never passed).
printf 'live::one\nlive::soak\nlive::idle\nlive::budgets\n' > "$scratch/checks-ns.txt"
no_soak_close() { # <no soak: true|false> <line of one>: the exit line
  tap="$scratch/ns.tap"
  printf '# live\n%s\n' "$2" > "$tap"
  failures=0
  for c in soak idle budgets; do report_measured "$c" 3 "not measured: not run (--no-soak)" > /dev/null; done
  live_close "$scratch/checks-ns.txt" "$1" > /dev/null
  tail -1 "$tap"
}
no_soak_green() { [ "$(no_soak_close true "ok one")" = "# exit 0" ] && grep -qx "ok soak # SKIP not measured: not run (--no-soak)" "$scratch/ns.tap"; }
expect 0 "issue 1156: a run without the soak, every check it ran ok, ends '# exit 0' and keeps the three skips" no_soak_green
no_soak_red() { [ "$(no_soak_close true "not ok one")" = "# exit 1" ]; }
expect 0 "issue 1156: a run without the soak with a red check still ends '# exit 1'" no_soak_red
no_soak_red_soak() {
  tap="$scratch/ns3.tap"
  printf '# live\nok one\nnot ok soak\n' > "$tap"
  failures=0
  for c in idle budgets; do report_measured "$c" 3 "not measured: not run (--no-soak)" > /dev/null; done
  live_close "$scratch/checks-ns.txt" true > /dev/null
  [ "$(tail -1 "$tap")" != "# exit 0" ]
}
expect 0 "issue 1156: a run without the soak whose soak says not ok still ends non-zero" no_soak_red_soak
# shellcheck disable=SC2016 # written as is
close_wired() { grep -qx '  if \[ "\$soak" = 1 \]; then live_close "\$checks" false; else live_close "\$checks" true; fi' "$root/scripts/rig-live.sh"; }
expect 0 "issue 1156: rig-live.sh leaves the three out of its exit line only when run with --no-soak" close_wired
night_unmeasured() { [ "$(no_soak_close false "ok one")" = "# exit 1" ]; }
expect 0 "issue 1156: a run with the soak whose soak was not measured still ends '# exit 1'" night_unmeasured
no_soak_unreported() {
  tap="$scratch/ns2.tap"
  printf '# live\nok one\n' > "$tap"
  failures=0
  live_close "$scratch/checks-ns.txt" true > /dev/null
  [ "$(tail -1 "$tap")" != "# exit 0" ]
}
expect 0 "issue 1156: a run without the soak that does not report the three at all ends non-zero" no_soak_unreported
expect 1 "AC-8b-1: a soak reported both ok and not measured is red" soak_run "ok one" "ok soak" "ok soak # SKIP not measured: x"

# --- AC-32: the tracking issue ------------------------------------------------------------------
# tracking_action <red|green> <open issue number, or empty>: what the nightly does.
action_is() { [ "$(tracking_action "$1" "$2")" = "$3" ]; }
expect 0 "AC-32: a red run with no open issue opens one" action_is red "" open
expect 0 "AC-32: a red run with an open issue adds to it" action_is red 412 "comment 412"
expect 0 "AC-32: a green run closes the open issue" action_is green 412 "close 412"
expect 0 "AC-32: a green run with no open issue does nothing" action_is green "" nothing
expect 0 "R-10: a night green only on the retry opens the issue, to list what was unreliable" action_is unreliable "" open
expect 0 "R-10: a night green only on the retry adds to the open issue" action_is unreliable 412 "comment 412"
expect 1 "AC-32: a verdict that is neither red nor green is refused" tracking_action unknown ""
expect 1 "AC-32: an open issue that is not a number is refused" tracking_action red "abc"

# tracking_body <report>: the checks that were not green, by name, and the counts; no reason
# lines, since a reason may quote a page.
printf '# live\nok one\nnot ok two\n#   the field holds "secret words" 0 times\nok soak # SKIP not measured: 12 traced\n# exit 1\n' > "$scratch/red.tap"
body_has() { tracking_body "$scratch/red.tap" | grep -qF -- "$1"; }
body_lacks() { ! tracking_body "$scratch/red.tap" | grep -qF -- "$1"; }
expect 0 "AC-32: the body names a failed check" body_has "live::two: failed"
expect 0 "AC-32: the body names a check not measured" body_has "live::soak: not measured"
expect 0 "AC-32: the body counts the checks" body_has "1 of 3 checks ok"
expect 0 "AC-32: the body leaves out a green check" body_lacks "live::one"
expect 0 "AC-32: the body never quotes a reason line" body_lacks "secret words"
expect 0 "AC-32: the body never quotes a not measured reason" body_lacks "12 traced"
printf 'two\nsoak\n' > "$scratch/unreliable.txt"
unreliable_said() { tracking_body "$scratch/red.tap" "$scratch/unreliable.txt" | grep -qxF -- "- live::two: unreliable (red, then ok on the retry)"; }
expect 0 "R-10: the body lists a check that passed only on the retry" unreliable_said
printf '# live\nnot ok two;rm -rf ~ [x](http://y)\nnot ok Some_Words here\n' > "$scratch/odd.tap"
odd_names() { ! tracking_body "$scratch/odd.tap" | grep -q "rm\|http\|Some"; }
printf 'live::quarantine_list\n' > "$scratch/broken.txt"
broken_said() { tracking_body "$scratch/red.tap" /dev/null "$scratch/broken.txt" | grep -qxF -- "- live::quarantine_list: failed (.config/quarantine.txt fails its check)"; }
expect 0 "R-10: a broken quarantine list is named in the issue (review 1 of PR 962)" broken_said
expect 0 "AC-32: the body takes only check names, never other text of the report" odd_names

# AC-31: the window tool is compiled once; `swift <script>` compiles on each call, 1.4 to 4.6 s,
# longer than the 2 s secure-field notice (trials 8 to 10 captured the pill after it had gone).
# shellcheck disable=SC2016 # written as is
compiled_windows() {
  [ "$(grep -c 'swift "$root/scripts/rig-windows.swift"' "$1")" -eq 0 ] \
    && grep -q '^swiftc -O "$root/scripts/rig-windows.swift" -o "$work/rig-windows"' "$1" \
    && [ "$(grep -c '"$work/rig-windows"\|rw ' "$1")" -ge 5 ]
}
expect 0 "AC-31: rig-live.sh uses the window tool compiled once, never the script on each call" compiled_windows "$here/scripts/rig-live.sh"

# AC-8b-1: rig-live.sh reads memory through the shared rules, exactly, with the tool compiled once,
# and the idle window's processes are found before it opens (review 2 of PR 962).
# shellcheck disable=SC2016 # written as is
memory_wiring() {
  grep -q '^swiftc -O "$root/scripts/responsible-pid.swift" -o "$work/responsible-pid"' "$1" \
    && grep -q '^export HM_RESPONSIBLE_PID="$work/responsible-pid"' "$1" \
    && grep -q 'hm_responsible_pids "$pid"' "$1" && grep -q 'hm_footprint_exact_kib "$p"' "$1" \
    && ! grep -q 'hm_footprint_kib\|responsible-pid.swift" "$pid"\|helper_pids' "$1" \
    && grep -qx 'crash_count() { crash_files "$work" "$HOME/Library/Logs/DiagnosticReports" "$crash_mark"; }' "$1" \
    && [ "$(grep -c 'hm_cpu_seconds $idle_pids' "$1")" -eq 2 ] && ! grep -q 'hm_cpu_seconds $(app_pids)' "$1"
}
expect 0 "AC-8b-1: rig-live.sh reads memory and crashes through the shared, tested rules" memory_wiring "$here/scripts/rig-live.sh"

# --- The wiring: each verdict reaches its line (the verifier of PR 959) ------------------------
# report_check runs a verdict and writes its check's line; stand-in verdicts give each status.
pass_v() { echo "fine"; }
fail_v() { echo "broken: $1"; return 1; }
unmeasured_v() { echo "not measured: none"; return 3; }
wired_line_is() { # <expected line> <verdict...>
  tap="$scratch/w.tap"
  : > "$tap"
  failures=0
  report_check wired "${@:2}" > /dev/null
  [ "$(head -1 "$tap")" = "$1" ]
}
expect 0 "AC-29: a verdict that passes reports ok" wired_line_is "ok wired" pass_v
expect 0 "AC-29: a verdict that fails reports not ok" wired_line_is "not ok wired" fail_v x
expect 0 "AC-29: a verdict not measured reports a SKIP" wired_line_is "ok wired # SKIP not measured: none" unmeasured_v
wired_reason() { tap="$scratch/w.tap"; : > "$tap"; failures=0; report_check wired fail_v "the field" > /dev/null; grep -qF "broken: the field" "$tap" && [ "$failures" -eq 1 ]; }
expect 0 "AC-29: a failing verdict's reason and count reach the report" wired_reason
said_v() { echo "memory grew 12 KiB"; }
wired_said() { tap="$scratch/w2.tap"; : > "$tap"; failures=0; report_check wired said_v > /dev/null; [ "$(cat "$tap")" = "$(printf 'ok wired\n#   memory grew 12 KiB')" ]; }
expect 0 "AC-8b-1: a passing verdict's numbers stay in the report, as a comment" wired_said
# --- Spec 1049, slice 1: checks awaiting a slice (rig/awaiting-checks.txt) ------------------------
# The made-up list's `two` awaits a slice: its own `not ok`, once, is not red; its `ok` is.
printf 'live::two 1049/6\ne2e::elsewhere 1049/3\n' > "$scratch/awaiting-two.txt"
awaiting_of() { # <report lines...>: the verdict with `two` awaiting
  RIG_AWAITING="$scratch/awaiting-two.txt" AWAITING="$scratch/awaiting-two.txt" verdict_of "$@"
}
expect 0 "an awaiting check's own not ok is not red" awaiting_of "ok one" "not ok two" "#   why two"
expect 1 "an awaiting check that reports ok is red: its slice takes it off the list" awaiting_of "ok one" "ok two"
expect 1 "an awaiting check missing from the report is red" awaiting_of "ok one"
expect 1 "an awaiting check not measured is red" awaiting_of "ok one" "ok two # SKIP no window"
expect 1 "an awaiting check reported twice is red" awaiting_of "ok one" "not ok two" "not ok two"
expect 1 "a check not on the list stays red when an awaiting one is not ok" awaiting_of "not ok one" "not ok two"
said_awaiting() {
  tap="$scratch/aw.tap"
  printf '# live\nok one\nnot ok two\n' > "$tap"
  AWAITING="$scratch/awaiting-two.txt" live_verdict "$scratch/checks.txt" > "$scratch/aw.out" \
    && grep -qx 'not ok two (awaiting spec 1049 slice 6)' "$scratch/aw.out"
}
expect 0 "the verdict says which slice an awaiting check waits for" said_awaiting
printf 'live::three 1049/6\n' > "$scratch/awaiting-three.txt"
# shellcheck disable=SC2016 # a script, written as is
expect 1 "a name on the awaiting list that is no check is red" \
  env -u RIG_AWAITING bash -c '. "$1/scripts/rig-e2e-lib.sh" && . "$1/scripts/rig-live-lib.sh" && AWAITING="$2" && tap="$3" && printf "# live\nok one\nok two\n" > "$tap" && failures=0 && live_verdict "$4"' \
  _ "$root" "$scratch/awaiting-three.txt" "$scratch/a3.tap" "$scratch/checks.txt"
closes_green() {
  tap="$scratch/ac.tap"
  printf '# live\nok one\nnot ok two\n' > "$tap"
  failures=1
  AWAITING="$scratch/awaiting-two.txt" live_close "$scratch/checks.txt" > /dev/null
  [ "$(tail -1 "$tap")" = "# exit 0" ]
}
expect 0 "a run whose only not ok awaits a slice ends its report '# exit 0'" closes_green
never_ran_stays_red() { # the first try never reported `two`; the retry neither: the merge is red
  printf '# live\nok one\nnot ok two\n#   reported 0 times, not once\n' > "$scratch/nr1.tap"
  printf '# live\nok one\n' > "$scratch/nr2.tap"
  merge_reports "$scratch/checks.txt" "$scratch/nr1.tap" "$scratch/nr2.tap" > "$scratch/nrm.tap"
  tap="$scratch/nrm.tap"
  ! AWAITING="$scratch/awaiting-two.txt" live_verdict "$scratch/checks.txt" > /dev/null 2>&1
}
expect 0 "an awaiting check that never reported stays red after the retry's merge" never_ran_stays_red
merged_exit() { # <expected exit line> <first report lines (|)> <retry report lines (|)> [no soak] [awaiting list]: issue 1166
  printf '%s' "$2" | tr '|' '\n' > "$scratch/mx1.tap"
  printf '%s' "$3" | tr '|' '\n' > "$scratch/mx2.tap"
  [ "$(AWAITING="${5:-$scratch/awaiting-two.txt}" merge_reports "$scratch/checks.txt" "$scratch/mx1.tap" "$scratch/mx2.tap" "${4:-false}" | tail -1)" = "$1" ]
}
expect 0 "issue 1166: an awaiting check's own not ok, on both tries, merges to '# exit 0'" \
  merged_exit "# exit 0" "# live|not ok one|not ok two|" "# live|ok one|not ok two|"
expect 0 "issue 1166: an awaiting check's own not ok first, missing on the retry, merges to '# exit 0'" \
  merged_exit "# exit 0" "# live|not ok one|not ok two|" "# live|ok one|"
expect 0 "issue 1166: an awaiting check that reports ok on the retry merges to '# exit 1'" \
  merged_exit "# exit 1" "# live|not ok one|not ok two|" "# live|ok one|ok two|"
expect 0 "issue 1166: an awaiting check that reports ok first merges to '# exit 1'" \
  merged_exit "# exit 1" "# live|ok one|ok two|" "# live|ok one|"
expect 0 "issue 1166: an awaiting check not measured merges to '# exit 1'" \
  merged_exit "# exit 1" "# live|not ok one|ok two # SKIP no window|" "# live|ok one|ok two # SKIP no window|"
expect 0 "issue 1166: an awaiting check that never reported merges to '# exit 1'" \
  merged_exit "# exit 1" "# live|not ok one|not ok two|#   reported 0 times, not once|" "# live|ok one|"
expect 0 "issue 1166: a check not on the list stays red in the merge when an awaiting one is not ok" \
  merged_exit "# exit 1" "# live|not ok one|not ok two|" "# live|not ok one|not ok two|"
expect 0 "issue 1166: an awaiting check skipped on a no-soak merge is still red" \
  merged_exit "# exit 1" "# live|ok one|ok two # SKIP no window|" "# live|ok one|ok two # SKIP no window|" true
printf 'two 1049/6\n' > "$scratch/awaiting-bad.txt"
expect 0 "issue 1166: an awaiting list that does not read awaits nothing: its error text names no check" \
  merged_exit "# exit 1" "# live|ok one|not ok two|" "# live|ok one|not ok two|" false "$scratch/awaiting-bad.txt"
no_retry_for_awaiting() {
  printf '# live\nok one\nnot ok two\n' > "$scratch/nra.tap"
  ! AWAITING="$scratch/awaiting-two.txt" needs_retry "$scratch/checks.txt" "$scratch/nra.tap" ""
}
expect 0 "an awaiting check's not ok alone does not start the retry" no_retry_for_awaiting
body_names_awaiting() {
  printf '# live\nok one\nnot ok two\n' > "$scratch/body.tap"
  AWAITING="$scratch/awaiting-two.txt" tracking_body "$scratch/body.tap" > "$scratch/body.out"
  grep -qx -- '- live::two: not ok, awaiting the slice that makes it pass' "$scratch/body.out" \
    && ! grep -q 'two: failed' "$scratch/body.out"
}
expect 0 "the tracking issue names an awaiting check as awaiting, not failed" body_names_awaiting
body_unreported_fails() {
  printf '# live\nok one\nnot ok two\n#   reported 0 times, not once\n' > "$scratch/body2.tap"
  AWAITING="$scratch/awaiting-two.txt" tracking_body "$scratch/body2.tap" > "$scratch/body2.out"
  grep -qx -- '- live::two: failed' "$scratch/body2.out" && ! grep -q awaiting "$scratch/body2.out"
}
expect 0 "the tracking issue names an awaiting check that never reported as failed" body_unreported_fails
# Issue 1285: the same with the line as `not_ok` writes it, not as a test imagines it: each reader of
# "reported 0 times, not once" must know it.
unreported_by_not_ok() { # <reader> <want its status>
  local got=0
  (tap="$scratch/real.tap" failures=0; printf '# live\nok one\n' > "$tap"; not_ok two "reported 0 times, not once" > /dev/null)
  case $1 in
    tracking_body) AWAITING="$scratch/awaiting-two.txt" tracking_body "$scratch/real.tap" | grep -qx -- '- live::two: failed' || got=1 ;;
    *) "$1" "$scratch/real.tap" two || got=1 ;;
  esac
  [ "$got" = "$2" ]
}
expect 0 "issue 1285: a check that never reported is not its own not ok" unreported_by_not_ok awaited 1
expect 0 "issue 1285: a check that never reported is read as such in the merge" unreported_by_not_ok not_reported 0
expect 0 "issue 1285: a check that never reported is failed in the tracking issue" unreported_by_not_ok tracking_body 0
real_live_list() { # the repository's own list reads, and each live name on it is a listed check
  local names t
  names=$(AWAITING="$root/rig/awaiting-checks.txt" awaiting_names live) || return 1
  for t in $names; do live_names "$root/rig/live-checks.txt" | grep -qx "$t" || { echo "$t is not a listed check"; return 1; }; done
}
expect 0 "rig/awaiting-checks.txt reads, and its live names are checks of rig/live-checks.txt" real_live_list

# --- Spec 1049 AC-6: the panel follows a drag (drag_verdict, on made-up sampler files) ---------

# drag_samples <mode> <file>: 200 display frames, 16.7 ms apart, of Hyper (96 pt) dragged left 2 pt
# a frame from x 900 on a 1512 by 884 usable area, with the panel (420 by 520) 8 pt to its left,
# bottoms level, as the window server reports them. Each mode spoils one thing:
#   follow   the panel keeps its offset in every frame, and never hops
#   hop      at frame 100 the panel hops to Hyper's right, sliding for 6 frames (100 ms)
#   lag      as hop, and in one frame before it the panel is 3 pt behind
#   jump     at frame 100 the panel moves 20 pt on the same side and stays: not a hop
#   hopback  a hop at frame 100 and another back at frame 115 (250 ms later)
#   gone     the panel is off screen from frame 150 (it closed during the drag)
#   never    no panel in any frame
#   outside  the usable area starts 200 pt from the left, so the last frames leave it
#   still    Hyper never moves (the drag did not happen)
#   nousable no usable area line
drag_samples() {
  awk -v mode="$1" 'BEGIN {
    OFS = "\t"
    if (mode != "nousable") printf "# usable %d 33 %d 884\n", (mode == "outside" ? 200 : 0), (mode == "outside" ? 1312 : 1512)
    hy = 800
    for (i = 0; i < 200; i++) {
      t = sprintf("%.1f", i * 16.7)
      hx = (mode == "still") ? 900 : 900 - 2 * i
      px = hx - 428; py = hy + 96 - 520
      if (mode == "lag" && i == 80) px += 3
      if ((mode == "hop" || mode == "hopback" || mode == "lag") && i >= 100) px = (i < 106) ? hx - 428 + 30 * (i - 99) : hx + 104
      if (mode == "hopback" && i >= 115) px = (i < 121) ? hx + 104 - 30 * (i - 114) : hx - 428
      if (mode == "jump" && i >= 100) px = hx - 448
      p = px "\t" py "\t420\t520"
      if (mode == "never" || (mode == "gone" && i >= 150)) p = "-\t-\t-\t-"
      print t, hx, hy, 96, 96, p
    }
    print "# cost samples=200 seconds=3.3 cpu_ms=90 per_second_ms=27.3"
  }' > "$2"
}
drag_case() { # <mode>: the verdict on that mode's samples (none: no file); its status is the case's
  [ "$1" = none ] || drag_samples "$1" "$scratch/drag-$1.tsv"
  drag_verdict "$scratch/drag-$1.tsv"
}
drag_status() { # <want status> <mode>
  local got=0
  drag_case "$2" > "$scratch/drag.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
no_hop() { drag_status 1 follow && grep -q '^no hop' "$scratch/drag.out" && ! grep -q 'without a hop' "$scratch/drag.out"; }
expect 0 "AC-6: a panel that keeps its offset but never hops is red only for the missing hop" no_hop
expect 0 "AC-6: a hop to Hyper's other side, with the offset held before and after it, is green" drag_status 0 hop
expect 0 "AC-6: one frame where the panel is 3 pt behind is red" drag_status 1 lag
expect 0 "AC-6: an offset that moves on the same side is not a hop, and is red" drag_status 1 jump
hop_back() { drag_status 1 hopback && grep -q '^a hop came within 400 ms' "$scratch/drag.out" && ! grep -q 'usable area' "$scratch/drag.out"; }
expect 0 "R-7: a hop back within 400 ms is red, for that reason" hop_back
expect 0 "R-8: a panel gone during the drag is red" drag_status 1 gone
expect 0 "AC-6: no panel in any frame (today's app) is red, not unmeasured" drag_status 1 never
expect 0 "AC-6: a panel outside the usable area is red" drag_status 1 outside
expect 0 "AC-6: a drag that never moved Hyper is not measured, never green" drag_status 3 still
expect 0 "AC-6: samples with no usable area are not measured" drag_status 3 nousable
expect 0 "AC-6: missing samples are not measured" drag_status 3 none
said_hops() { drag_case hop > "$scratch/drag.out" 2>&1; grep -q ', 1 hops;' "$scratch/drag.out" && grep -q '^cost samples=200 ' "$scratch/drag.out"; }
expect 0 "AC-6: the verdict counts the hop and states the sampler's own cost" said_hops

expect 0 "#1028: a Dock click that kept, restored and opened Home is green" dock_verdict kept restored home kept kept
expect 1 "#1028: a correction lost to a Dock click is red" dock_verdict "lost: #home" restored home kept kept
expect 1 "#1028: a minimised Home left in the Dock is red" dock_verdict kept "still minimised" home kept kept
expect 1 "#1028: a closed Home not opened at its home page is red" dock_verdict kept restored "opened at #history" kept kept
expect 1 "#1028: a correction lost to ⌘Tab is red" dock_verdict kept restored home "lost: #home" kept
expect 1 "#1028: a correction lost to a click on Home is red" dock_verdict kept restored home kept "lost: #home"
expect 1 "#1028: a case not run is red" dock_verdict kept "" home kept kept
expect 1 "#1028: a way back not run is red" dock_verdict kept restored home kept ""
# --- Spec 1037, R-9: the command key warms the Commands host, the dictation key does not --------
fn_ok='[{"port":4321,"hit":"models"},{"port":4321,"hit":"rig"}]'
cmd_ok='[{"port":4321,"hit":"models"},{"port":4399,"hit":"models"},{"port":4399,"hit":"rig-scored"}]'
expect 0 "R-9: a warm-up of the Commands host before the command, none on dictation, is green" \
  warm_verdict 4399 rig-scored "$fn_ok" "$cmd_ok"
expect 1 "R-9: the dictation key warming the Commands host is red (Q-8)" \
  warm_verdict 4399 rig-scored '[{"port":4399,"hit":"models"},{"port":4321,"hit":"rig"}]' "$cmd_ok"
expect 1 "R-9: a dictation key press that never landed is red, never a pass" \
  warm_verdict 4399 rig-scored '[{"port":4321,"hit":"models"}]' "$cmd_ok"
expect 1 "R-9: no warm-up of the Commands host on the command key is red" \
  warm_verdict 4399 rig-scored "$fn_ok" '[{"port":4321,"hit":"models"},{"port":4399,"hit":"rig-scored"}]'
expect 1 "R-9: a warm-up after the command was sent is red" \
  warm_verdict 4399 rig-scored "$fn_ok" '[{"port":4399,"hit":"rig-scored"},{"port":4399,"hit":"models"}]'
expect 1 "R-9: a warm-up of cleanup's host alone is red" \
  warm_verdict 4399 rig-scored "$fn_ok" '[{"port":4321,"hit":"models"},{"port":4321,"hit":"rig-scored"}]'
expect 1 "R-9: a command key press that never landed is red" \
  warm_verdict 4399 rig-scored "$fn_ok" '[{"port":4399,"hit":"models"}]'
expect 1 "R-9: the rig's requests unread is red" warm_verdict 4399 rig-scored "" ""
# #1559: the rounds of rig/fixture/KeyFilter.swift: <taken> <lost> <left out> <clean of each Escape round> [<one more Escape round> <its result>]
key_filter_rounds() {
  local i
  {
    printf 'kind\tgap us\tresult\tsaid\twait ms\n'
    for ((i = 0; i < $1; i++)); do printf 'press\t0\ttaken\t\t3\n'; done
    for ((i = 0; i < $2; i++)); do printf 'release\t150\tlost\tlet go by 1 more\t-\n'; done
    for ((i = 0; i < $3; i++)); do printf 'typed\t0\tleft out: refused\t\t-\n'; done
    for ((i = 0; i < $4; i++)); do printf 'after\t-\tclean\t2 down, 2 up\t-\nagain\t-\tclean\tevent Key(Escape)\t-\n'; done
    [ -z "${5:-}" ] || printf '%s\t-\t%s\t1 up, 2 down, 2 up\t-\n' "$5" "$6"
  } > "$scratch/key-filter.tsv"
  key_filter_verdict "$scratch/key-filter.tsv"
}
expect 0 "#1559: no click or key lost behind the closing key is green" key_filter_rounds 48 0 0 8
expect 0 "#1559: a few rounds left out are still green" key_filter_rounds 40 0 8 6
expect 1 "#1559: one release lost is red" key_filter_rounds 47 1 0 8
expect 1 "#1559: an Escape that leaks to another app is red" key_filter_rounds 48 0 0 7 after leaked
expect 1 "#1559: an Escape swallowed after the close is red" key_filter_rounds 48 0 0 7 after swallowed
expect 1 "#1559: an Escape the next filter did not take is red" key_filter_rounds 48 0 0 7 again 'not taken'
expect 1 "#1559: too few rounds is red, never green" key_filter_rounds 39 0 9 8
expect 1 "#1559: Escape checked too few times is red" key_filter_rounds 48 0 0 5
expect 1 "#1559: rounds never made are red" key_filter_verdict "$scratch/no-key-filter.tsv"
# What a round that was not clean heard in the 3 s after its result: <words of the red line> <kind> <result> <came by> <came ms> <read ms> <helper race>
key_filter_arrival() {
  key_filter_rounds 48 0 0 7 > /dev/null
  printf '%s\t-\t%s\tsaid\t-\t%s\t%s\t%s\t%s\n' "${@:2}" >> "$scratch/key-filter.tsv"
  ! key_filter_verdict "$scratch/key-filter.tsv" > "$scratch/key-filter.said" && grep -qF -- "$1" "$scratch/key-filter.said"
}
expect 0 "#1559: a press the filter took after the look is red, and says when" \
  key_filter_arrival "Escape again, not taken (said): its second press came 480 ms after its post, taken by the filter" again 'not taken' filter 480 481 -
expect 0 "#1559: a press taken in time whose report was late says so" \
  key_filter_arrival "its second press came 2 ms after its post, taken by the filter, its report read at 900 ms" again 'not taken' filter 2 900 -
expect 0 "#1559: a press heard behind the filters after the look is red, and says so" \
  key_filter_arrival "(said): came 1200 ms after its post, behind the filters" after swallowed behind 1200 - -
expect 0 "#1559: a press behind the filters at once is not called late" \
  key_filter_arrival "its second press came 1 ms after its post, behind the filters" again leaked behind 1 - -
expect 0 "#1559: a press nobody reported or saw is red, and says no more than that" \
  key_filter_arrival "its second press neither reported by the filter nor seen behind it in 3 s" again 'not taken' never - - -
expect 0 "#1559: the helper's own race is red, and says so" \
  key_filter_arrival "its second press came 1 ms after its post, behind the filters; the helper may have dropped the filter" again leaked behind 1 - yes
expect 0 "#1559: a table without those columns reads as before" \
  key_filter_arrival "Escape again, not taken (said)" again 'not taken'
# Spec 1291 AC-33: the call app opens the microphone from 9000 to 9500 and lets go from 45000 to 45100.
call_noticed() { # <the sensor's lines, as "ms who says since">...
  local l
  printf 'opening\t9000\nopened\t9500\nclosing\t45000\nclosed\t45100\n' > "$scratch/call-app.tsv"
  for l in "$@"; do printf '%s\n' "$l" | tr ' ' '\t'; done > "$scratch/call-watch.tsv"
  call_noticed_verdict "$scratch/call-app.tsv" "$scratch/call-watch.tsv"
}
none="4000 - no -"
expect 0 "AC-33: a call seen, called one at 30 s and seen to stop is green" \
  call_noticed "3000 unreadable no" "$none" "9400 P soon 9380" "20000 P soon 9380" "39380 P call 9380" "45050 - no"
expect 1 "AC-33: a call never seen is red" call_noticed "$none" "20000 - no"
expect 1 "AC-33: a call seen late is red" call_noticed "$none" "12000 P soon 11980" "41980 P call 11980" "45050 - no"
expect 1 "AC-33: a microphone in use that never becomes a call is red" call_noticed "$none" "9400 P soon 9380" "45050 - no"
expect 1 "AC-33: a call at once is red" call_noticed "$none" "9400 P call 9380" "45050 - no"
expect 0 "AC-33: 30 s count from the start, however late the line that sees it" \
  call_noticed "$none" "9900 P soon 9380" "39380 P call 9380" "45050 - no"
expect 1 "AC-33: a call 1 ms early is red" call_noticed "$none" "9400 P soon 9380" "39379 P call 9380" "45050 - no"
expect 1 "AC-33: a call 1.6 s late is red" call_noticed "$none" "9400 P soon 9380" "40981 P call 9380" "45050 - no"
expect 1 "AC-33: a call with no moment for its start is red" call_noticed "$none" "9400 P soon 9380" "39380 P call -" "45050 - no"
expect 1 "AC-33: a call that never ends is red" call_noticed "$none" "9400 P soon 9380" "39380 P call 9380"
expect 1 "AC-33: an end seen late is red" call_noticed "$none" "9400 P soon 9380" "39380 P call 9380" "48000 - no"
expect 1 "AC-33: a call lost half way is red" call_noticed "$none" "9400 P soon 9380" "39380 P call 9380" "41000 - no"
expect 1 "AC-33: a call that ends unreadable is red" call_noticed "$none" "9400 P soon 9380" "39380 P call 9380" "45050 unreadable no"
expect 1 "AC-33: another app with the microphone before is red" \
  call_noticed "4000 Q soon 3980" "9400 P soon 9380" "39380 P call 9380" "45050 - no"
expect 1 "AC-33: a sensor that cannot read is red" call_noticed "4000 unreadable no"
expect 1 "AC-33: a call never made is red" call_noticed_verdict "$scratch/no-call.tsv" "$scratch/call-watch.tsv"
expect 1 "AC-33: a sensor that never ran is red" call_noticed_verdict "$scratch/call-app.tsv" "$scratch/no-call.tsv"
expect 0 "AC-33: a sensor that costs nothing is green" call_rest_verdict 0.00 1.20 300 "9000 9900 11048"
expect 1 "AC-33: a sensor that works at rest is red" call_rest_verdict 0.90 1.20 300 "9000 9900 9900"
expect 0 "AC-33: what sounds cost is said, not judged" call_rest_verdict 0.00 9.00 300 "9000 9900 9900"
expect 1 "AC-33: a sensor that adds over 2 MB at rest is red" call_rest_verdict 0.00 1.20 300 "9000 11049 9900"
expect 1 "AC-33: a sensor that sound makes grow over 2 MB is red" call_rest_verdict 0.00 1.20 300 "9000 9900 11049"
call_rest_not_measured() { local got=0; call_rest_verdict "$@" || got=$?; [ "$got" -eq 3 ]; }
expect 0 "AC-33: sounds it never heard are not measured" call_rest_not_measured 0.00 0.00 2 "9000 9900 9900"
expect 0 "AC-33: a sensor that left is not measured" call_rest_not_measured 0.00 "" 300 "9000 9900 9900"
expect 0 "AC-33: a footprint that was not read is not measured" call_rest_not_measured 0.00 1.20 300 "9000 9900"
# Spec 1291: when the sensor read, from its thread's running time. Key-down at 10000, recording 40 ms later.
sense_read() { # <when the thread was found> <the ms it ran at>...: "<reads before the recording> <after>"
  local at
  { printf 'thread\t%s\n' "$1"; shift; for at in "$@"; do printf '%s\t900\n' "$at"; done; } > "$scratch/thread.tsv"
  printf '40000\t10000\n' > "$scratch/start.tsv"
  sense_reads "$scratch/thread.tsv" "$scratch/start.tsv" | cut -f2,3 | tr '\t' ' '
}
sense_read_is() { local want=$1; shift; [ "$(sense_read "$@")" = "$want" ]; }
expect 0 "spec 1291: growths close together are one reading" sense_read_is "1 0" 5000 10005 10010 10015
expect 0 "spec 1291: two readings, one after the recording was there" sense_read_is "1 1" 5000 10005 10200
expect 0 "spec 1291: a reading long before or after the dictation is not its own" sense_read_is "0 0" 5000 9900 12500
expect 0 "spec 1291: a thread found too late says nothing of the start" sense_read_is "- -" 10010 10015
sense_no_thread() { : > "$scratch/thread.tsv"; [ "$(sense_reads "$scratch/thread.tsv" "$scratch/start.tsv")" = "$(printf '40000\t-\t-')" ]; }
expect 0 "spec 1291: with no such thread the reads are not known" sense_no_thread
sense_main_thread() { printf 'main\t5000\n10005\t900\n' > "$scratch/thread.tsv"; [ "$(sense_reads "$scratch/thread.tsv" "$scratch/start.tsv")" = "$(printf '40000\t-\t-')" ]; }
expect 0 "spec 1291: the work of the main thread is no reading" sense_main_thread
# A dictation's start without and with the sensor. <launches> <listed> <starts of each launch the sensor
# read at, of 6> <first, later and slowest later in ms, without> <the same, with>
sense_starts() {
  local i k
  for ((i = 1; i <= $1; i++)); do
    printf 'without\t%d\tfirst\t%d000\t-\t-\nwith\t%d\tfirst\t%d000\t%d\t0\n' "$i" "$4" "$i" "$7" $(($3 > 0))
    for k in 1 2 3 4; do
      printf 'without\t%d\tlater\t%d000\t-\t-\nwith\t%d\tlater\t%d000\t%d\t1\n' "$i" "$5" "$i" "$8" $(($3 > k))
    done
    printf 'without\t%d\tlater\t%d000\t-\t-\nwith\t%d\tlater\t%d000\t%d\t0\n' "$i" "$6" "$i" "$9" $(($3 > 5))
  done > "$scratch/sense.tsv"
  sense_starts_verdict "$scratch/sense.tsv" "$2"
}
sense_not_measured() { local got=0; sense_starts "$@" || got=$?; [ "$got" -eq 3 ]; }
expect 0 "spec 1291: a dictation that starts as fast beside the sensor is green" sense_starts 8 30 6 60 40 50 62 41 52
expect 0 "spec 1291: exactly at each limit is green" sense_starts 8 30 6 60 40 50 70 45 60
expect 1 "spec 1291: a median 6 ms longer is red" sense_starts 8 30 6 60 40 50 60 46 50
expect 1 "spec 1291: a tail 11 ms longer is red" sense_starts 8 30 6 60 40 50 60 40 61
expect 1 "spec 1291: a first dictation 11 ms longer is red" sense_starts 8 30 6 60 40 50 71 40 50
sense_half_slow() { # 4 of 8 firsts 30 ms longer: the upper middle value is one of them
  sense_starts 8 30 6 60 40 50 60 40 50 > /dev/null
  awk -F'\t' -v OFS='\t' '$1 == "with" && $3 == "first" && $2 > 4 { $4 = 90000 } { print }' "$scratch/sense.tsv" > "$scratch/sense-half.tsv"
  sense_starts_verdict "$scratch/sense-half.tsv" 30
}
expect 1 "spec 1291: half of the first dictations longer is red" sense_half_slow
expect 0 "spec 1291: 7 launches are not measured" sense_not_measured 7 30 6 60 40 50 60 40 50
expect 0 "spec 1291: too few sound processes are not measured" sense_not_measured 8 6 6 60 40 50 60 40 50
expect 0 "spec 1291: a sensor that read at no start is not measured" sense_not_measured 8 30 0 60 40 50 60 40 50
expect 0 "spec 1291: a sensor that read at fewer than half of the starts is not measured" sense_not_measured 8 30 2 60 40 50 60 40 50
sense_firsts_read() { # <of the 8 firsts, how many the sensor read at>; it read at every later start
  sense_starts 8 30 6 60 40 50 60 40 50 > /dev/null
  awk -F'\t' -v OFS='\t' -v read="$1" '$1 == "with" && $3 == "first" { $5 = ($2 <= read) } { print }' "$scratch/sense.tsv" > "$scratch/sense-firsts.tsv"
  sense_starts_verdict "$scratch/sense-firsts.tsv" 30
}
expect 0 "spec 1291: a sensor that read at half of the first dictations is measured" sense_firsts_read 4
sense_firsts_unread() { local got=0 said; said=$(sense_firsts_read 3) || got=$?; [ "$got" -eq 3 ] && grep -qF "at 3 of 8 of the first after a launch" <<< "$said"; }
expect 0 "spec 1291: a sensor that read at 3 of the 8 first dictations is not measured" sense_firsts_unread
expect 1 "spec 1291: a delay is red even when no reading was seen" sense_starts 8 30 0 60 40 50 60 46 50
sense_says() { sense_starts 8 30 0 60 40 50 60 40 51 | grep -qF "$1"; }
expect 0 "spec 1291: the verdict says in words that the sensor did not read" sense_says "the sensor read at 0 of 48 starts"
expect 0 "spec 1291: the verdict prints every value" sense_says "with the sensor: first after a launch 60.0 60.0 60.0 60.0 60.0 60.0 60.0 60.0; later 40.0"
expect 0 "spec 1291: 8 firsts and 8 slowest of 48 are over 50 ms" sense_says "16 of 48 over 50 ms"
# It runs by hand only: on no night's list, and its run gives the live job no verdict.
sense_by_hand() {
  ! grep -q '^live::call_sense_delays_no_dictation$' "$here/rig/live-checks.txt" \
    && [ "$(grep -c '^  report_check call_sense_delays_no_dictation sense_starts_verdict ' "$here/scripts/rig-live.sh")" -eq 1 ] \
    && grep -qx "        if: github.event_name == 'workflow_dispatch' && inputs.sense_starts" "$wf" \
    && [ "$(grep -c '^        if: .*!inputs.sense_starts' "$wf")" -eq 3 ] && parts_leave_it_alone
}
# With one of the runs by hand the matrix is `alone` (scripts/test-rig-live-parts.sh), and nothing of a part runs then.
parts_leave_it_alone() {
  [ "$(grep -c "^        if: .*matrix.part != 'alone'$" "$wf")" -eq 5 ] && [ "$(grep -c "^        if: matrix.part == 'long'$" "$wf")" -eq 1 ]
}
expect 0 "spec 1291: the comparison of a dictation's start runs by hand only" sense_by_hand
# shellcheck disable=SC2016 # a workflow's expression, written as is
expect 0 "spec 1291: the app's logs of each start of the comparison are kept" \
  grep -qxF '            ${{ runner.temp }}/live/sense-*/logs' "$wf"
# #1293: a recording of the steady tone, whole or not.
tone_of() { # <what happens to it>: the line rig-tone.py reads from two seconds of it
  python3 "$here/scripts/rig-tone.py" make "$scratch/tone.wav" 1 && python3 - "$scratch" "$1" << 'PY' && python3 "$here/scripts/rig-tone.py" read "$scratch/cut.wav" | tr '\t' ' '
import sys, wave
folder, what = sys.argv[1:]
with wave.open(folder + "/tone.wav") as w:
    pcm = w.readframes(48000 + 24000)[2 * 777:]
ms = 48  # bytes
two = pcm[: 2000 * ms]
def without(at, long): return pcm[: at * ms] + pcm[(at + long) * ms : (2000 + long) * ms]
cut = {
    "whole": two,
    "one piece": without(900, 20),
    "five pieces": without(900, 100),
    "eight pieces": without(900, 160),
    "five buffers": two[: 900 * ms] + pcm[900 * ms + 2560 : 2000 * ms + 2560],
    "two places": without(400, 20)[: 1200 * ms] + without(400, 20)[1220 * ms :],
    "silent start": bytes(300 * ms) + two[300 * ms :],
    "silent middle": two[: 900 * ms] + bytes(50 * ms) + two[950 * ms :],
    "one buffer silent": two[: 903 * ms] + bytes(512) + two[903 * ms + 512 :],
    "one buffer silent in step": two[: 901 * ms] + bytes(512) + two[901 * ms + 512 :],
    "silence": bytes(2000 * ms),
}[what]
with wave.open(folder + "/cut.wav", "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(24000)
    w.writeframes(cut)
PY
}
tone_is() { local want=$1; [ "$(tone_of "$2")" = "$want" ]; }
expect 0 "#1293: a whole recording has no hole" tone_is "2000 1 0 0 0" whole
expect 0 "#1293: 20 ms left out are a hole" tone_is "2000 1 0 1 0" "one piece"
expect 0 "#1293: 100 ms left out are a hole" tone_is "2000 1 0 1 0" "five pieces"
expect 0 "#1293: 160 ms left out are a hole" tone_is "2000 1 0 1 0" "eight pieces"
expect 0 "#1293: five buffers of the sound system left out are a hole" tone_is "2000 1 0 1 0" "five buffers"
expect 0 "#1293: pieces left out in two places are two holes" tone_is "1980 1 0 2 0" "two places"
tone_starts_silent() { local ms tone start holes rest; read -r ms tone start holes rest <<< "$(tone_of "silent start")"; [ "$ms $tone $holes" = "2000 1 0" ] && [ "$start" -ge 290 ] && [ "$start" -le 305 ]; }
expect 0 "#1293: silence at the start is told from a hole" tone_starts_silent
tone_middle_silent() { local ms tone start holes silent; read -r ms tone start holes silent <<< "$(tone_of "silent middle")"; [ "$tone $start $holes" = "1 0 1" ] && [ "$silent" -ge 30 ] && [ "$silent" -le 55 ]; }
expect 0 "#1293: silence in the middle is one hole" tone_middle_silent
expect 0 "#1293: one buffer of silence is a hole wherever it falls" tone_is "2000 1 0 1 0" "one buffer silent"
expect 0 "#1293: and with nothing moved after it" tone_is "2000 1 0 1 0" "one buffer silent in step"
expect 0 "#1293: a recording with no tone says so" tone_is "2000 0 0 0 0" silence
# A dictation's start without and with the busy programs. <launches> <hundredths of a core they used> <first,
# later and slowest later in ms, without> <the same, with> [one recording beside them: <ms> <tone> <silent start> <holes>]
busy_starts() {
  local i k kind ms cores first later slow one
  for ((i = 1; i <= $1; i++)); do
    for kind in without with; do
      if [ "$kind" = with ]; then cores=$2 first=$6 later=$7 slow=$8; else cores=0 first=$3 later=$4 slow=$5; fi
      for k in 1 2 3 4 5 6; do
        ms=$later
        [ "$k" = 1 ] && ms=$first
        [ "$k" = 6 ] && ms=$slow
        one="1960 1 0 0"
        if [ "$i$kind$k" = "${busy_where:-3with4}" ]; then one=${9:-$one}; fi
        # shellcheck disable=SC2086 # four columns
        printf '%s\t%d\t%s\t%d000\t2000\t%s\t%s\t%s\t%s\t0\t%s\t%d\n' "$kind" "$i" "$([ "$k" = 1 ] && echo first || echo later)" "$ms" $one "${busy_whose:-unknown}" "$cores"
      done
    done
  done > "$scratch/busy.tsv"
  busy_starts_verdict "$scratch/busy.tsv"
}
busy_not_measured() { local got=0; busy_starts "$@" || got=$?; [ "$got" -eq 3 ]; }
# One start's own database, through the script's own query and join to the verdict's columns.
busy_history() { # <what is wrong with the third dictation>
  local i wait sound state data_dir="$scratch/busy-data"
  rm -rf "$data_dir" && mkdir -p "$data_dir/history"
  {
    echo "CREATE TABLE dictations (id INTEGER PRIMARY KEY, started_ms INTEGER, state TEXT);
      CREATE TABLE trace (id INTEGER PRIMARY KEY, history_id INTEGER, kind TEXT, started_ms INTEGER);
      CREATE TABLE span (trace_id INTEGER, name TEXT, duration_us INTEGER, fields TEXT);"
    for i in 1 2 3 4 5 6; do
      wait='{"press_wait_us":1500}' sound='{}' state='done'
      if [ "$i" = 3 ]; then
        case "$1" in no-wait) wait='{}' ;; no-sound) sound='{"no_audio":true}' ;; failed) state=failed ;; late) wait='{"press_wait_us":151500}' ;; esac
      fi
      echo "INSERT INTO dictations VALUES ($i, $i, '$state'); INSERT INTO trace VALUES (10$i, $i, 'dictation', $i);
        INSERT INTO span VALUES (10$i, 'dictation', 9000000, '$wait'), (10$i, 'mic_start', 45678, '$sound'), (10$i, 'capture', 2001234, '{}');"
    done
  } | sqlite3 "$data_dir/history/history.sqlite3"
  busy_rows | while read -r _ start held; do printf '%s\t%s\t1960\t1\t0\t0\t0\t-\n' "$start" "$held"; done | busy_join with 3 290 6
}
busy_history_is() { [ "$(busy_history "$1" | sed -n "$2p")" = "$(printf %b "$3")" ]; }
expect 0 "#1293: a start's rows have the press's wait in both times" busy_history_is good 3 'with\t3\tlater\t47178\t2002\t1960\t1\t0\t0\t0\t-\t290'
expect 0 "#1293: a start's own first dictation is its first" busy_history_is good 1 'with\t3\tfirst\t47178\t2002\t1960\t1\t0\t0\t0\t-\t290'
expect 0 "#1293: and its second is not" busy_history_is good 2 'with\t3\tlater\t47178\t2002\t1960\t1\t0\t0\t0\t-\t290'
expect 0 "#1293: a press the engine took 150 ms late is a late start" busy_history_is late 3 'with\t3\tlater\t197178\t2152\t1960\t1\t0\t0\t0\t-\t290'
expect 0 "#1293: a dictation with no sound is lost, not left out" busy_history_is no-sound 1 'with\t3\tlost\t1'
expect 0 "#1293: a dictation that failed is lost, not left out" busy_history_is failed 1 'with\t3\tlost\t1'
expect 0 "#1293: a dictation without its press's wait is not counted as good" busy_history_is no-wait 1 'with\t3\tlost\t1'
busy_with_row() { # <status> <row added to a good run>
  local got=0
  busy_starts 8 290 60 40 50 60 40 50 > /dev/null
  printf %b "$2" >> "$scratch/busy.tsv"
  busy_starts_verdict "$scratch/busy.tsv" || got=$?
  [ "$got" -eq "$1" ]
}
expect 0 "#1293: one dictation lost beside 8 good launches is red" busy_with_row 1 'with\t17\tlost\t1\n'
expect 0 "#1293: one dictation lost without the busy programs is not measured" busy_with_row 3 'without\t17\tlost\t1\n'
busy_ends() { printf %b "$1" > "$scratch/over.tsv"; busy_over "$scratch/over.tsv"; }
expect 0 "#1293: a lost dictation ends the run" busy_ends 'with\t2\tlost\t1\n'
expect 0 "#1293: a recording without the tone ends the run" busy_ends 'with\t2\tfirst\t47178\t2002\t1960\t0\t0\t0\t0\t-\t290\n'
expect 1 "#1293: a good start does not end the run" busy_ends 'with\t2\tfirst\t47178\t2002\t1960\t1\t0\t0\t0\t-\t290\n'
expect 0 "#1293: a dictation as good on a busy Mac is green" busy_starts 8 290 60 40 50 62 45 60
expect 0 "#1293: exactly at each limit is green" busy_starts 8 200 60 40 50 110 60 100 "1860 1 0 0"
expect 1 "#1293: a median 21 ms longer is red" busy_starts 8 290 60 40 50 60 61 70
expect 1 "#1293: a tail 51 ms longer is red" busy_starts 8 290 60 40 50 60 40 101
expect 1 "#1293: a first dictation 51 ms longer is red" busy_starts 8 290 60 40 50 111 40 50
busy_red() { local got=0; busy_starts "$@" > "$scratch/busy-said" || got=$?; [ "$got" -eq 1 ]; }
expect 0 "#1293: one recording with a hole is red" busy_red 8 290 60 40 50 60 40 50 "1960 1 0 1"
expect 0 "#1293: one recording 101 ms shorter is red" busy_red 8 290 60 40 50 60 40 50 "1859 1 0 0"
expect 0 "#1293: one recording that begins with 101 ms of silence is red" busy_red 8 290 60 40 50 60 40 50 "1960 1 101 0"
expect 0 "#1293: a hole is red even when the busy programs hardly ran" busy_red 8 10 60 40 50 60 40 50 "1960 1 0 1"
expect 0 "#1293: busy programs that did not run are not measured" busy_not_measured 8 0 60 40 50 60 40 50
expect 0 "#1293: busy programs that used under two cores are not measured" busy_not_measured 8 199 60 40 50 60 40 50
expect 0 "#1293: a recording without the tone is not measured" busy_not_measured 8 290 60 40 50 60 40 50 "1960 0 0 0"
expect 0 "#1293: 7 launches are not measured" busy_not_measured 7 290 60 40 50 60 40 50
busy_no_rows() { local got=0; busy_starts_verdict "$scratch/nothing.tsv" || got=$?; [ "$got" -eq 3 ]; }
expect 0 "#1293: no rows are not measured" busy_no_rows
busy_rig_holes() { local busy_where=3without4; busy_not_measured 8 290 60 40 50 60 40 50 "1960 1 0 1"; }
expect 0 "#1293: holes without the busy programs that nobody else heard for are not measured" busy_rig_holes
busy_tone_hole() { local busy_whose=test; busy_starts 8 290 60 40 50 60 40 50 "1960 1 0 1" > /dev/null; }
expect 0 "#1293: a hole the other program heard too is the tone's" busy_tone_hole
busy_tone_hole_short() { local busy_whose=test; busy_red 8 290 60 40 50 60 40 50 "1859 1 0 1"; }
expect 0 "#1293: the tone's own hole excuses no lost beginning" busy_tone_hole_short
busy_app_hole() { local busy_whose=app busy_where=$1; busy_red 8 290 60 40 50 60 40 50 "1960 1 0 1"; }
expect 0 "#1293: a hole only HyperMe has is red" busy_app_hole 3with4
expect 0 "#1293: a hole only HyperMe has is red without the busy programs too" busy_app_hole 3without4
# Two recordings of the same tone at two rates, as HyperMe and the other program make them, through the
# script's own reading of the app's database and the other's log. <what the tone did> <what HyperMe did>: places in
# ms from the recording's start, `<ms>:<long>` for silence and `<ms>x<long>` for a piece left out. HyperMe hears
# the tone with its holes, and its own come on top.
heard_twice() {
  local work="$scratch/heard" root="$here" data_dir="$scratch/heard/data"
  rm -rf "$work" && mkdir -p "$data_dir/history/audio"
  # The first sample came 40 ms after the press: `mic_start` ended 60 ms after it, when the sample was 20 ms old.
  sqlite3 "$data_dir/history/history.sqlite3" "CREATE TABLE trace (id INTEGER, history_id INTEGER, kind TEXT, started_ms INTEGER);
    CREATE TABLE span (trace_id INTEGER, name TEXT, duration_us INTEGER, fields TEXT);
    INSERT INTO trace VALUES (70, 7, 'dictation', $((1798406000960 + ${heard_late:-0})));
    INSERT INTO span VALUES (70, 'mic_start', 60000, '{\"first_sample_ago_us\":20000}');"
  printf 'hearing 48000 1798406000000\t123\n%b' "${heard_log:-}" > "$work/heard-3.tsv"
  python3 - "$work" "$1" "$2" "${heard_ms:-4000}" << 'PY' && busy_whose 3 7
import math, re, struct, sys, wave
work, tone_did, app_did, heard_ms = sys.argv[1:]
def cut(pcm, rate, what, begins):
    for at, kind, long in re.findall(r"(\d+)([:x])(\d+)", what):
        a, n = (begins + int(at)) * rate // 1000, int(long) * rate // 1000
        pcm = pcm[:a] + ([0] * n + pcm[a + n :] if kind == ":" else pcm[a + n :])
    return pcm
# The player stops: silence, and the wave goes on from where it was. Both hear the same.
def source(rate):
    pcm = [int(8000 * math.sin(2 * math.pi * 409.1 * i / rate)) for i in range(rate * 5)]
    for at, _, long in re.findall(r"(\d+)([:])(\d+)", tone_did):
        a, n = (1000 + int(at)) * rate // 1000, int(long) * rate // 1000
        pcm = pcm[:a] + [0] * n + pcm[a:]
    return pcm
app = cut(source(24000)[24000:], 24000, app_did, 0)[:48000]
with wave.open(work + "/data/history/audio/7.wav", "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(24000)
    w.writeframes(struct.pack(f"<{len(app)}h", *app))
heard = source(48000)[: 48 * int(heard_ms)]
open(work + "/heard-3.tsv.pcm", "wb").write(struct.pack(f"<{len(heard)}h", *heard))
PY
}
heard_is() { local want=$1; shift; [ "$(heard_twice "$@")" = "$want" ]; }
expect 0 "#1293: a hole that both have, alike, is the tone's" heard_is test 900:11 ""
expect 0 "#1293: two holes that both have are the tone's" heard_is test "400:11 1500:11" ""
heard_late_is() { local heard_late=$1; shift; heard_is "$@"; }
expect 0 "#1293: a hole that both have with the clocks 80 ms apart is the tone's" heard_late_is 80 test 900:11 ""
expect 0 "#1293: and with the clocks 80 ms apart the other way" heard_late_is -80 test 900:11 ""
expect 1 "#1293: with the clocks 130 ms apart nothing is the tone's" heard_late_is 130 test 900:11 ""
expect 0 "#1293: silence only HyperMe has is HyperMe's" heard_is app "" 900:11
expect 0 "#1293: a piece only HyperMe left out is HyperMe's" heard_is app "" 900x20
expect 0 "#1293: HyperMe's hole far from the tone's is HyperMe's" heard_is app 900:11 1200:11
expect 0 "#1293: HyperMe's hole 130 ms from the tone's is HyperMe's" heard_is app 900:11 1041:11
expect 0 "#1293: HyperMe's silence 60 ms after the tone's is HyperMe's" heard_is app 900:11 960:11
expect 0 "#1293: a piece HyperMe left out 80 ms after the tone's hole is HyperMe's" heard_is app 900:11 980x20
expect 1 "#1293: a longer silence at the tone's hole is not the tone's" heard_is test 900:11 900:100
expect 1 "#1293: a piece left out at the tone's hole is not the tone's" heard_is test 900:11 895x40
expect 1 "#1293: one more silent buffer just after the tone's hole is not the tone's" heard_is test 900:11 916:11
heard_not_ours() { [ "$(heard_twice "$1" "")" != app ]; }
expect 0 "#1293: a tone that stops twice in a row is not called HyperMe's" heard_not_ours "900:11 914:11"
heard_sample() { heard_twice 900:11 "" > /dev/null && grep -q 'begins 1000 ms into' "$scratch/heard/busy-tone.txt"; }
expect 0 "#1293: a recording begins with its first sample, not when the engine heard of it" heard_sample
heard_short() { local heard_ms=2500; heard_is unknown 900:11 ""; }
expect 0 "#1293: a recording the other program did not hear to the end is unknown" heard_short
heard_lost() { local heard_log='lost 512\t124\n'; heard_is unknown 900:11 ""; }
expect 0 "#1293: a program that lost a piece itself says nothing" heard_lost
heard_kept() { heard_twice 900:11 "" > /dev/null && [ -s "$scratch/heard/busy-3-7-heard.wav" ] && grep -q 'here \[(9' "$scratch/heard/busy-tone.txt"; }
expect 0 "#1293: what the other program heard, and where the holes are, are kept" heard_kept
busy_by_hand() {
  ! grep -q '^live::busy_mac_loses_no_dictation$' "$here/rig/live-checks.txt" \
    && [ "$(grep -c '^  report_check busy_mac_loses_no_dictation busy_starts_verdict ' "$here/scripts/rig-live.sh")" -eq 1 ] \
    && grep -qx "        if: github.event_name == 'workflow_dispatch' && inputs.busy_starts && !inputs.sense_starts && !inputs.meeting_budgets" "$wf" \
    && [ "$(grep -c '^        if: .*!inputs.busy_starts' "$wf")" -eq 1 ] && parts_leave_it_alone
}
expect 0 "#1293: the comparison on a busy Mac runs by hand only" busy_by_hand
expect 0 "#1224: two real presses with their waits are green" press_wait_verdict "0 43400"
expect 1 "#1224: a real press with no press time is red" press_wait_verdict "1700 none"
expect 1 "#1224: a wait from another clock is red" press_wait_verdict "1700 2295438063920"
expect 1 "#1224: one press traced of two is red" press_wait_verdict "1700"
expect 1 "#1224: waits not read are red" press_wait_verdict ""
expect 0 "#1567: the selected text sent by a real shift-return is green" include_key_verdict "0 1 0"
expect 1 "#1567: the selected text sent before the key is red" include_key_verdict "1 2 0"
expect 1 "#1567: a key that sends nothing is red" include_key_verdict "0 0 0"
expect 1 "#1567: a key the app in front gets too is red" include_key_verdict "0 1 1"
expect 1 "#1567: requests not read are red" include_key_verdict " 0"
expect 1 "#1567: no card is red" include_key_verdict ""

expect 0 "#1061: Home fitted onto the display is green" home_on_screen_verdict "304 40 720 480 0 0 1024 768" "40 720 480"
expect 1 "#1061: Home centred instead of moved the least is red" home_on_screen_verdict "152 144 720 480 0 0 1024 768" "40 720 480"
expect 1 "#1061: Home shrunk on a display it fits is red" home_on_screen_verdict "304 40 700 480 0 0 1024 768" "40 720 480"
expect 1 "#1061: Home 516 points off the right of the display is red" home_on_screen_verdict "820 40 720 480 0 0 1024 768" "40 720 480"
expect 1 "#1061: Home above the display is red" home_on_screen_verdict "100 -20 720 480 0 0 1024 768" "40 720 480"
expect 1 "#1061: a frame not read is red" home_on_screen_verdict "gesture: none of the app's 0 windows has a minimise button" "40 720 480"
expect 1 "#1061: a frame not taken is red" home_on_screen_verdict "" "40 720 480"
expect 0 "design 9: the virtual input with the tone playing is ok" input_verdict "BlackHole 2ch" "BlackHole 2ch" 1
expect 1 "design 9: a tone stopped is red" input_verdict "BlackHole 2ch" "BlackHole 2ch" 0
expect 1 "design 9: another input is red" input_verdict "MacBook Microphone" "BlackHole 2ch" 1

# --- #1107: a real click on a tab (tab_click_verdict, on made-up reader trees) -----------------
# tab_trees <folder> <tab shown after the Chat click> <after the To do click> [noframe]: the
# reader's lines as rig-live.sh keeps them; `none` leaves that tree out.
tab_trees() {
  local frame='"frame":[600,300,80,28],'
  [ "${4:-}" = noframe ] && frame=""
  mkdir -p "$1"
  tab_tree() { # <shown>
    printf '{"depth":0,"role":"AXWindow","title":"Quick panel"}\n'
    for t in todo chat dictations; do
      printf '{"depth":1,%s"id":"tab:%s","role":"AXButton","value":%s}\n' "$frame" "$t" "$([ "$1" = "$t" ] && echo 1 || echo 0)"
    done
  }
  tab_tree todo > "$1/opened.jsonl"
  [ "$2" = none ] || tab_tree "$2" > "$1/chat.jsonl"
  [ "$3" = none ] || tab_tree "$3" > "$1/todo.jsonl"
}
tab_status() { # <want status> <chat> <todo> [noframe]
  local got=0
  rm -rf "$scratch/tabs"
  tab_trees "$scratch/tabs" "$2" "$3" "${4:-}"
  tab_click_verdict "$scratch/tabs" > "$scratch/tabs.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "#1107: Chat then To do shown after a click on each is ok" tab_status 0 chat todo
expect 0 "#1107: a click on Chat that leaves To do shown is red" tab_status 1 todo todo
expect 0 "#1107: a click on To do that leaves Chat shown is red" tab_status 1 chat chat
expect 0 "#1107: a tree not read after a click is red" tab_status 1 chat none
expect 0 "#1107: tabs with no frame to click are red" tab_status 1 chat todo noframe
tab_click_status_none() { local got=0; tab_click_verdict "$scratch/no-tabs" > /dev/null 2>&1 || got=$?; [ "$got" = 3 ]; }
expect 0 "#1107: no tree after a click on Hyper is not measured" tab_click_status_none

# --- Spec 1049 slice 4 (AC-7): paste again and double-click on Dictations (made-up trees) --------
# dictation_trees <folder> <fault>: the files rig-live.sh keeps, good unless <fault> names one
# thing wrong; `none` leaves out the first tree.
dictation_trees() {
  local d=$1 shown=dictations first=41 value="Remind me to water the plants on Friday." keys="" escaped=""
  rm -rf "$d"
  mkdir -p "$d"
  case "$2" in
    todo) shown=todo ;;
    older) first=40 ;;
    twice) value="Remind me to water the plants on Friday.Remind me to water the plants on Friday." ;;
    keys) keys='keydown code=36' ;;
    esc) escaped='keydown code=53' ;;
  esac
  printf '41\tRemind me to water the plants on Friday.\n' > "$d/newest.tsv"
  tree() { # <shown tab>
    printf '{"depth":0,"role":"AXWindow","title":"Quick panel"}\n'
    for t in todo chat dictations; do
      printf '{"depth":1,"frame":[600,300,80,28],"id":"tab:%s","role":"AXButton","value":%s}\n' "$t" "$([ "$1" = "$t" ] && echo 1 || echo 0)"
    done
    if [ "$1" = dictations ]; then
      printf '{"depth":2,"frame":[600,340,400,28],"id":"row:dictation:%s","title":"Remind me to water the plants on Friday."}\n' "$first"
      printf '{"depth":2,"frame":[600,370,400,28],"id":"row:dictation:39","title":"Remind me to water the plants on Friday."}\n'
    fi
  }
  [ "$2" = none ] || tree todo > "$d/opened.jsonl"
  tree "$shown" > "$d/dictations.jsonl"
  [ "$2" = novalue ] || printf '%s' "$value" > "$d/value.txt"
  printf '%s' "${keys:+$keys
}" > "$d/keys.txt"
  if [ "$2" != noafter ]; then
    tree dictations > "$d/after.jsonl"
    [ "$2" != letgo ] || printf '{"depth":2,"id":"click-to-choose"}\n' >> "$d/after.jsonl"
  fi
  [ "$2" = stayed ] || echo yes > "$d/gone.txt"
  printf '%s' "${escaped:+$escaped
}" > "$d/esc-keys.txt"
}
paste_again_status() { # <want status> <fault>
  local got=0
  dictation_trees "$scratch/paste-again" "$2"
  paste_again_verdict "$scratch/paste-again" > "$scratch/pa.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "AC-7: Dictations not shown after a click on its tab is red" paste_again_status 1 todo
expect 0 "AC-7: a first row other than the newest dictation is red" paste_again_status 1 older
expect 0 "AC-7: a field that holds the text twice (or the old text) is red" paste_again_status 1 twice
expect 0 "AC-7: no field read after ⌘↵ is red" paste_again_status 1 novalue
expect 0 "AC-7: a panel key that reached the fixture is red" paste_again_status 1 keys
expect 0 "AC-7: no tree after a click on Hyper is not measured (paste again)" paste_again_status 3 none
expect 0 "5.4, AC-7: no tree read after ⌘↵ is red" paste_again_status 1 noafter
expect 0 "5.4, AC-7: Click to choose after ⌘↵ (HyperMe's own ⌘V let the keys go) is red" paste_again_status 1 letgo
expect 0 "5.4, AC-7: the panel still open 5 s after a real Esc that followed ⌘↵ is red" paste_again_status 1 stayed
expect 0 "5.4, AC-7: an Esc after ⌘↵ that reached the fixture is red" paste_again_status 1 esc
expect 0 "AC-7: ⌘↵ on the newest dictation pastes its text alone into the fixture, keys still held" paste_again_status 0 good
# double_click_files <folder> <fault>: as rig-live.sh keeps them, good unless <fault> names one.
double_click_files() {
  local d=$1 clip="Remind me to water the plants on Friday." hash="#history/41" gone=yes
  rm -rf "$d"
  mkdir -p "$d"
  case "$2" in
    clip) clip="rig-live clipboard 1234" ;;
    hash) hash="#history" ;;
    stayed) gone="" ;;
  esac
  printf '41\tRemind me to water the plants on Friday.\n' > "$d/newest.tsv"
  if [ "$2" != none ]; then
    printf '{"depth":2,"frame":[600,340,400,28],"id":"row:dictation:%s"}\n' "$([ "$2" = norow ] && echo 40 || echo 41)" > "$d/opened.jsonl"
  fi
  printf '%s' "$clip" > "$d/clip.txt"
  printf '%s\n' "$hash" > "$d/hash.txt"
  [ -z "$gone" ] || echo yes > "$d/gone.txt"
}
double_click_status() { # <want status> <fault>
  local got=0
  double_click_files "$scratch/double-click" "$2"
  double_click_verdict "$scratch/double-click" > "$scratch/dc.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "AC-7: no row of the newest dictation to double-click is red" double_click_status 1 norow
expect 0 "AC-7: a double-click that left the clipboard as it was is red" double_click_status 1 clip
expect 0 "AC-7: a double-click that opened Home elsewhere than the item is red" double_click_status 1 hash
expect 0 "AC-7: the panel still open after History opened is red" double_click_status 1 stayed
expect 0 "AC-7: no tree after a click on Hyper is not measured (double-click)" double_click_status 3 none
expect 0 "AC-7: a double-click copies the dictation, opens History at it and closes the panel" double_click_status 0 good

# --- Spec 1049 slice 3 (AC-8): a hovered mail row (hover_verdict, on made-up reader trees) ------
# hover_trees <folder> <over: buttons shown, space-separated or none> <away: same> [noframe|nomail]:
# the reader's lines as rig-live.sh keeps them; `missing` leaves that tree out.
hover_trees() {
  local frame='"frame":[520,340,400,28],' kind=mail b
  [ "${4:-}" = noframe ] && frame=""
  [ "${4:-}" = nomail ] && kind=task
  mkdir -p "$1"
  hover_tree() { # <buttons shown>
    printf '{"depth":0,"role":"AXWindow","title":"Quick panel"}\n'
    printf '{"depth":2,"id":"row:task:3","frame":[520,312,400,28]}\n'
    printf '{"depth":2,%s"id":"row:%s:14"}\n' "$frame" "$kind"
    for b in $1; do [ "$b" = none ] || printf '{"depth":3,"id":"%s:%s:14"}\n' "$b" "$kind"; done
  }
  hover_tree none > "$1/opened.jsonl"
  [ "$2" = missing ] || hover_tree "$2" > "$1/over.jsonl"
  [ "$3" = missing ] || hover_tree "$3" > "$1/away.jsonl"
}
hover_status() { # <want status> <over> <away> [noframe|nomail]
  local got=0
  rm -rf "$scratch/hover"
  hover_trees "$scratch/hover" "$2" "$3" "${4:-}"
  hover_verdict "$scratch/hover" > "$scratch/hover.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "AC-8: Reply, Draft and ⋯ under the pointer, gone when it leaves, is ok" hover_status 0 "reply draft more" none
expect 0 "AC-8: no ⋯ under the pointer is red" hover_status 1 "reply draft" none
expect 0 "AC-8: no buttons under the pointer is red" hover_status 1 none none
expect 0 "AC-8: buttons still shown after the pointer left is red" hover_status 1 "reply draft more" "draft"
expect 0 "AC-8: no tree with the pointer on the row is red" hover_status 1 missing none
expect 0 "AC-8: no tree with the pointer away is red" hover_status 1 "reply draft more" missing
expect 0 "AC-8: a mail row with no frame to move to is red" hover_status 1 "reply draft more" none noframe
expect 0 "AC-8: no mail row is red" hover_status 1 "reply draft more" none nomail
# #1221: run 2d's first click waits for a settled app, once Hyper is on screen.
# shellcheck disable=SC2016 # the script's own words, written as is
waits_before_hover() { # <rig-live.sh>
  sed -n '/run 2d: no Reply task/,/click_hyper "run 2d"/p' "$1" \
    | grep -Eo 'until_n 30 bubble_up|sleep "\$SETTLED_S"|click_hyper "run 2d"|start_click [$][(]field_centre[)]' | tr '\n' '|' \
    | grep -qxF 'until_n 30 bubble_up|start_click $(field_centre)|sleep "$SETTLED_S"|click_hyper "run 2d"|'
}
expect 0 "#1221: the mail row's check clicks Hyper only on a settled app" waits_before_hover "$root/scripts/rig-live.sh"
# The same for every start from run 2b on, whatever its first real click or drag is; run 2d's
# start_click is early on purpose.
every_start_settles() { # <rig-live.sh>
  awk '/^# --- Run 2b:/ { from = 1 }
       / start_app / { settled = 0; on = from }
       /sleep "\$SETTLED_S"/ { settled = 1 }
       on && /^ .*(click_hyper "|"\$gesture" (click|doubleclick|drag|hold) )|^ +front$/ { clicks++; if (!settled) { print "line " NR ": " $0; bad = 1 } }
       END { exit bad || !clicks }' "$1"
}
expect 0 "#1221: every start waits for a settled app before its first real click" every_start_settles "$root/scripts/rig-live.sh"
# shellcheck disable=SC2016 # the script's own words, written as is
sed '/# --- Run 2h:/,$ { /sleep "\$SETTLED_S"/d; }' "$root/scripts/rig-live.sh" > "$scratch/unsettled.sh"
expect 1 "#1221: a start whose first real click does not wait is red" every_start_settles "$scratch/unsettled.sh"
# shellcheck disable=SC2016 # written as is
grep -vF 'sleep "$SETTLED_S"' "$root/scripts/rig-live.sh" > "$scratch/no-wait.sh"
expect 1 "#1221: the mail row's check without that wait is caught" waits_before_hover "$scratch/no-wait.sh"
# #1493: the round in the password field leaves the text field empty, and in an empty field the caret
# is at its start whether or not the click landed (run 51927196640).
# shellcheck disable=SC2016 # the script's own words, written as is
letter_before_outside() { # <rig-live.sh>
  sed -n '/d="\$ask_box\/outside"$/,/click_outside "\$d"/p' "$1" | grep -qx '    "$gesture" key a hid'
}
expect 0 "#1493: the click outside is made in a field that holds a letter" letter_before_outside "$root/scripts/rig-live.sh"
# 1293 AC-4: on a workday from 06:00 the morning card is up after a start, and its ↵ opens Home (run
# 52231362934): each start of run 2l puts it away right after the wait, before any click or key.
starts_with_no_card() { # <rig-live.sh>
  [ "$(sed -n '/^if .*start_app meeting-card /,/^report_check recording_sign/p' "$1" \
    | awk 'waited && $0 == "  no_start_card 2l" { n++ } { waited = ($1 == "sleep" && $2 == "\"$SETTLED_S\"") } END { print n + 0 }')" = 2 ] \
    && sed -n '/^no_start_card() { # <run>$/,/^}$/p' "$1" | grep -qx '  clear_pill'
}
expect 0 "1293 AC-4: run 2l puts the morning card away before its first gesture" starts_with_no_card "$root/scripts/rig-live.sh"
for n in 1 2; do
  awk -v n="$n" '$0 == "  no_start_card 2l" && ++seen == n { next } { print }' "$root/scripts/rig-live.sh" > "$scratch/card-up.sh"
  expect 1 "1293 AC-4: a start of run 2l that leaves the card up is caught ($n)" starts_with_no_card "$scratch/card-up.sh"
  awk -v n="$n" '$0 == "  no_start_card 2l" && ++seen == n { print "  front" } { print }' "$root/scripts/rig-live.sh" > "$scratch/card-late.sh"
  expect 1 "1293 AC-4: a click before the card is put away is caught ($n)" starts_with_no_card "$scratch/card-late.sh"
done
sed '/^no_start_card() { # <run>$/,/^}$/s/^  clear_pill$/  :/' "$root/scripts/rig-live.sh" > "$scratch/card-kept.sh"
expect 1 "1293 AC-4: a card that is not put away is caught" starts_with_no_card "$scratch/card-kept.sh"
# Run 52349448283: the script's own pill_point took the place of the library's, so no click of the black
# pill had a point. What rig-live.sh sources and itself share one set of names.
# shellcheck disable=SC2329 # called through expect
names_once() { # <rig-live.sh>
  local f twice
  twice=$(for f in "$1" "$root"/scripts/{rig-e2e-lib,rig-live-lib,sample-lib,rig-live-meetings,rig-live-bundle}.sh; do
    grep -oE '^[a-z_0-9]+\(\)' "$f" | sort -u
  done | sort | uniq -d)
  [ -z "$twice" ] || { echo "defined in two files: $twice"; return 1; }
}
expect 0 "1364: no function of the live run has the name of another file's" names_once "$root/scripts/rig-live.sh"
sed 's/^page_point() {$/pill_point() {/' "$root/scripts/rig-live.sh" > "$scratch/twice.sh"
expect 1 "1364: a second pill_point is caught" names_once "$scratch/twice.sh"
# The same run: the morning card was up at the countdown, whose pill is then 96 pt wide.
countdown_with_no_card() { # <rig-live.sh>
  sed -n '/^if start_app countdown /,/^  ends=/p' "$1" \
    | awk '$0 == "  no_start_card 2d" { n += waited } { waited = ($1 == "sleep" && $2 == "\"$SETTLED_S\"") } END { exit n != 1 }'
}
expect 0 "1364 AC-4: the morning card is put away before the countdown" countdown_with_no_card "$root/scripts/rig-live.sh"
sed '/^  no_start_card 2d$/d' "$root/scripts/rig-live.sh" > "$scratch/card-up.sh"
expect 1 "1364 AC-4: a countdown that leaves the card up is caught" countdown_with_no_card "$scratch/card-up.sh"
# The same run: the open sign was "closed" by a click from the list read before it opened.
sign_closed_afresh() { # <rig-live.sh>
  sed -n '/^  sign_seen() {$/,/^  }$/p' "$1" > "$scratch/seen.sh"
  # shellcheck disable=SC2016 # the script's own words
  grep -qF 'if meet_sign_up && read -r _ x y w h <<< "$(meet_sign_row)"; then "$gesture" click' "$scratch/seen.sh" \
    && grep -qF 'until_n 5 meet_sign_closed || missed_click' "$scratch/seen.sh"
}
expect 0 "1293 AC-5: the sign is closed where it is now, and seen closed" sign_closed_afresh "$root/scripts/rig-live.sh"
sed 's/if meet_sign_up && read -r _ x/if read -r _ x/' "$root/scripts/rig-live.sh" > "$scratch/old-list.sh"
expect 1 "1293 AC-5: a click from an old list is caught" sign_closed_afresh "$scratch/old-list.sh"
sign_is_closed() { # <what the reader says>
  (
    work="$scratch/closed"
    mkdir -p "$work/panel"
    said=$1
    meet_sign_up() { :; }
    meet_sign_read() { echo "$said" > "$work/panel/sign.jsonl"; }
    meet_sign_closed
  )
}
expect 0 "1293 AC-5: a sign without a named button is closed" sign_is_closed '{"role":"AXButton","title":"","label":"Recording. 0:05"}'
expect 1 "1293 AC-5: one with Stop is open" sign_is_closed '{"role":"AXButton","title":""} {"role":"AXButton","title":"Stop"}'
expect 1 "1293 AC-5: one that says nothing is not closed" sign_is_closed ''
# The same run: a hosted Mac starts with Reduce motion on, so AC-5's full motion has to be asked for, and
# what was there comes back at the end, for the retry. Until then it is full: a Hyper that stands still would
# hide what the soak and idle are there to see.
motion_put_back() { # <rig-live.sh>
  # shellcheck disable=SC2016 # the script's own words
  [ "$(grep -xE 'motion_was=.*rw motion.*|ask_motion (full|reduced)|motion_was=""|(el)?if HYPERME_NO_WALKTHROUGH=1 (HYPERME_PERF_LOG=[^ ]+ )?start_app black-pill.*|  if start_app run3 .*' "$1" \
    | sed -E 's/^motion_was=""/none/; s/^motion_was=.*/was/; s/^ *(el)?if .*/start/; s/^ask_motion //' | tr '\n' ' ')" = "none was full start reduced start full start " ] \
    && sed -n '/^stop_all() {$/,/^}$/p' "$1" | grep -qx '  \[ -n "$motion_was" \] && ask_motion "$motion_was"'
}
expect 0 "1364 AC-5: full motion is asked for, and what was there comes back" motion_put_back "$root/scripts/rig-live.sh"
sed '/^ask_motion full$/d' "$root/scripts/rig-live.sh" > "$scratch/motion.sh"
expect 1 "1364 AC-5: a run that takes full motion for granted is caught" motion_put_back "$scratch/motion.sh"
# shellcheck disable=SC2016 # the script's own words
awk '$0 == "ask_motion full" && ++n == 2 { $0 = "ask_motion \"$motion_was\"" } { print }' "$root/scripts/rig-live.sh" > "$scratch/still.sh"
expect 1 "AC-8b-1: a soak and idle with a Hyper that stands still are caught" motion_put_back "$scratch/still.sh"
expect 0 "#1221: a settled app is one up for 20 s" grep -qx 'SETTLED_S=20' "$root/scripts/rig-live.sh"
# <reads> is what the button reads, one a time, the last one for good; `-` cannot be read.
click_ended() { # <reads> <want word> <want status> <want in the reason>
  (
    echo "$1" | tr ' ' '\n' > "$scratch/reads"
    : > "$scratch/stuck.txt"
    tick=0 tap="$scratch/ended.tap"
    # shellcheck disable=SC2329 # called through button_state
    rw() {
      local now
      now=$(head -1 "$scratch/reads")
      if [ "$(wc -l < "$scratch/reads")" -gt 1 ]; then sed 1d "$scratch/reads" > "$scratch/reads2"; mv "$scratch/reads2" "$scratch/reads"; fi
      if [ "$now" = - ]; then echo "pointer unknown"; else echo "pointer 500 344 left $now"; fi
    }
    name_stuck_click "$scratch/stuck.txt" "click 500 344"
    start_click_word "$scratch/stuck.txt" > "$scratch/start-click.txt"
    got=0
    why=$(start_click_verdict "$scratch/start-click.txt") || got=$?
    [ "$(cat "$scratch/start-click.txt")" = "$2" ] && [ "$got" = "$3" ] && [[ "$why" == *"$4"* ]]
  )
}
expect 0 "#1221: a button let go is ok" click_ended "up" up 0 "0 stuck"
expect 0 "#1221: a button let go within 2 s is ok" click_ended "down down up" up 0 "0 stuck"
expect 0 "#1221: a button let go after that is red, by its number" click_ended "down down down down down down up" late 1 "#1221"
expect 0 "#1221: a button never let go is red, by its number" click_ended "down" lost 1 "#1221"
expect 0 "#1221: a button that cannot be read is not measured" click_ended "-" unread 3 "not measured"
start_click_none() { local got=0; start_click_verdict "$scratch/no-start-click.txt" || got=$?; [ "$got" = 3 ]; }
expect 0 "#1221: no click in the start is not measured" start_click_none
# start_click itself: <under: yes|no> <gesture's status> <reads>; what it left goes to st.txt.
start_block() {
  (
    echo "$3" | tr ' ' '\n' > "$scratch/reads"
    : > "$scratch/stuck.txt"; : > "$scratch/freed.txt"; rm -f "$scratch/start-click.txt"
    tick=0 tap="$scratch/block.tap" failures=0 app_started_ms=0
    : > "$tap"
    # shellcheck disable=SC2329 # these are called by start_click
    {
      rw() {
        local now
        now=$(head -1 "$scratch/reads")
        if [ "$(wc -l < "$scratch/reads")" -gt 1 ]; then sed 1d "$scratch/reads" > "$scratch/reads2"; mv "$scratch/reads2" "$scratch/reads"; fi
        echo "pointer 500 344 left $now"
      }
      fixture_under() { [ "$under" = yes ]; }
      posted() { name_stuck_click "$scratch/stuck.txt" "$*"; return "$ends"; }
      freeing() { echo "$*" >> "$scratch/freed.txt"; }
    }
    under=$1 ends=$2 gesture=posted gesture_bin=freeing
    start_click 5 6 "$scratch/stuck.txt" "$scratch/start-click.txt" > /dev/null
    echo "$(cat "$scratch/start-click.txt" 2> /dev/null || echo none) $(grep -c 'click 5 6' "$scratch/freed.txt") $(grep -c . "$scratch/stuck.txt")"
  )
}
block_is() { [ "$(start_block "$1" "$2" "$3")" = "$4" ]; } # word, freeing clicks, stuck lines left
downs="down down down down down down down down down down down"
expect 0 "#1221: a click in the start that let go needs no freeing" block_is yes 0 "up" "up 0 0"
expect 0 "#1221: a stuck one is read before it is freed, and then not blamed on" block_is yes 0 "$downs down down up" "lost 2 0"
expect 0 "#1221: one that cannot be freed stays named" block_is yes 0 "down" "lost 3 1"
expect 0 "#1221: with the fixture not under the point nothing is clicked" block_is no 0 "up" "none 0 0"
expect 0 "#1221: a click that was not posted has no word" block_is yes 1 "up" "none 0 0"
expect 0 "#1221: one posted but not taken by the system (status 3) is read, not left out" block_is yes 3 "$downs down down up" "lost 2 0"
expect 0 "#1221: a press the system never took is not a click that ended well" block_is yes 3 "up" "untaken 0 0"
untaken_red() { local got=0 why; echo untaken > "$scratch/untaken.txt"; why=$(start_click_verdict "$scratch/untaken.txt") || got=$?; [ "$got" = 1 ] && [[ "$why" == "#1221: "*"not taken"* ]]; }
expect 0 "#1221: that click is red, by its number" untaken_red
late_said() { (tap="$scratch/late.tap" tick=0; : > "$tap"; echo 0 > "$scratch/n"
  # shellcheck disable=SC2329 # called by name_stuck_click
  button_state() { local n; n=$(cat "$scratch/n"); echo $((n + 1)) > "$scratch/n"; if [ "$n" -lt 2 ]; then echo down; else echo up; fi; }
  : > "$scratch/stuck.txt"; name_stuck_click "$scratch/stuck.txt" "click 1 2"
  [ ! -s "$scratch/stuck.txt" ] && grep -q '^#   #1221: .*up within 2 s: click 1 2$' "$tap"); }
expect 0 "#1221: a release that comes late, within 2 s, is in the report" late_said
stuck_named() { # <file's text> <check status> <want in the report> <not in it>
  (
    tap="$scratch/named.tap" stuck_clicks="$scratch/stuck.txt" failures=0
    : > "$tap"
    printf '%s' "$1" > "$stuck_clicks"
    # shellcheck disable=SC2329 # called by report_check
    says() { echo "no panel"; return "$1"; }
    report_check green_check says 0 > /dev/null
    report_check some_check says "$2" > /dev/null
    grep -qF "$3" "$tap" && ! grep -qF "$4" "$tap"
  )
}
expect 0 "#1221: a red check after a stuck button names it, with a green one between" stuck_named "still down 2 s after: click 1 2" 1 "#   #1221, still down 2 s after: click 1 2 no panel" "ok some_check #"
expect 0 "#1221: a check not measured after a stuck button names it" stuck_named "still down 2 s after: click 1 2" 3 "ok some_check # SKIP #1221, still down" "not ok"
expect 0 "#1221: a red check with no stuck button does not" stuck_named "" 1 "#   no panel" "#1221"
# shellcheck disable=SC2016 # the script's own line, written as is
expect 0 "#1221: the click's own line is written by the real gesture wrapper" grep -qxF '  name_stuck_click "$stuck_clicks" "$*"' "$root/scripts/rig-live.sh"
# shellcheck disable=SC2016 # the script's own line, written as is
forgets() { sed -n '/^start_app() {/,/^}/p' "$root/scripts/rig-live.sh" | grep -qxF '  : > "$stuck_clicks"'; }
expect 0 "#1221: a new start of the app forgets the last one's stuck clicks" forgets
# --- A click asked for and not made (runs 52054337583, 52064110191) ----------------------------
from_live() { sed -n "/^$1() {/,/^}/p" "$root/scripts/rig-live.sh"; }
missed_begin() {
  tap="$scratch/miss.tap" missed_clicks="$scratch/missed.txt" stuck_clicks="" failures=0 work="$scratch"
  : > "$tap"; : > "$missed_clicks"; rm -f "$missed_clicks.told"
}
miss_reported() ( # a green verdict after a missed click is red and says so; so is the next check
  missed_begin
  report_check before true > /dev/null
  missed_click "over the field" 2> /dev/null
  forget_told_clicks # a start of the app before any report
  report_check first true > /dev/null
  report_check second true > /dev/null
  forget_told_clicks # the next start, once reported
  report_check after true > /dev/null
  [ "$(grep -E '^(not )?ok ' "$tap" | tr '\n' ' ')" = "ok before not ok first not ok second ok after " ] \
    && [ "$(grep -c '^#   a click was asked for and not made: over the field; *$' "$tap")" = 2 ]
)
expect 0 "a click not made turns its run's checks red, green verdicts too, and no later run's" miss_reported
miss_after_report() ( # a miss after a report, in the same start, names itself only
  missed_begin
  missed_click one 2> /dev/null
  report_check first true > /dev/null
  missed_click two 2> /dev/null
  report_check second true > /dev/null
  grep -A1 '^not ok second$' "$tap" | grep -q 'not made: two;' && ! grep -A1 '^not ok second$' "$tap" | grep -q 'one'
)
expect 0 "a click not made after a report is told without the ones already told" miss_after_report
miss_unmeasured() ( missed_begin; missed_click x 2> /dev/null; report_check c eval 'echo "not measured: y"; (exit 3)' > /dev/null; grep -qx 'not ok c' "$tap" )
expect 0 "a check not measured after a click not made is red" miss_unmeasured
# shellcheck disable=SC2329 # called by the script's own functions
fixture_clicks() { # <points right of the field's edge that are free, from> <gesture's status>
  free=$1 ends=$2
  flog="$scratch/miss-flog"; echo "ready pid=1 field=240,330,520,28" > "$flog"; : > "$scratch/miss-clicked"
  fixture_under() { [ "$1" -ge $((240 + free)) ]; }
  window_at() { echo "hyperme (1) layer 25 'Tauri App'"; }
  posted() { echo "$*" >> "$scratch/miss-clicked"; return "$ends"; }
  sleep() { :; }
  until_n() { shift; "$@"; }
  fx() { :; }
  gesture=posted
  eval "$(from_live field_centre)"; eval "$(from_live click_beside)"; eval "$(from_live front)"
}
beside_free() ( missed_begin; fixture_clicks 400 0; click_beside "$scratch/beside" 44; [ "$(cat "$scratch/beside")" = yes ] && [ "$(cat "$scratch/miss-clicked")" = "click 644 344" ] && [ ! -s "$missed_clicks" ] )
expect 0 "a click beside a card is made in the first free part of the field" beside_free
beside_covered() ( missed_begin; fixture_clicks 900 0; click_beside "$scratch/beside" 44 2> /dev/null; [ "$(cat "$scratch/beside")" != yes ] && [ ! -s "$scratch/miss-clicked" ] && [ -s "$missed_clicks" ] )
expect 0 "with the whole field covered no click is made, and that is a missed one" beside_covered
front_beside() ( missed_begin; fixture_clicks 300 0; front > /dev/null 2>&1; [ "$(cat "$scratch/miss-clicked")" = "click 544 344" ] && [ ! -s "$missed_clicks" ] )
expect 0 "front clicks beside a card that covers the middle of the field" front_beside
front_covered() ( missed_begin; fixture_clicks 900 0; front > /dev/null 2>&1; [ -s "$missed_clicks" ] )
expect 0 "front that finds no free part of the field is a missed click" front_covered
expect 1 "no gesture's skip is only a line in the report" grep -nE 'say .*no click' "$root/scripts/rig-live.sh" "$root/scripts/rig-live-lib.sh"
# shellcheck disable=SC2016 # the script's own line, written as is
start_forgets_told() { from_live start_app | grep -qxF '  forget_told_clicks'; }
expect 0 "a new start of the app forgets the missed clicks already told" start_forgets_told

# The real wrapper, with stand-ins for what it calls: a gesture that failed is still a failure.
wrapper_status() {
  (
    work="$scratch" tap="$scratch/w.tap" clicks="$scratch/w-clicks.tsv" stuck_clicks="$scratch/stuck.txt"
    last_check=x last_prompt=down last_gesture=x gesture_bin=fails
    # shellcheck disable=SC2329 # these are called by logged_gesture
    { fails() { return 4; }; rw() { echo "pointer 1 2 left up"; }; desktop_prompt() { echo down; }; front_app() { echo x; }; window_at() { echo x; }; }
    eval "$(sed -n '/^logged_gesture() {/,/^}/p' "$root/scripts/rig-live.sh")"
    logged_gesture click 1 2
  )
}
gesture_said() ( # what the helper said about #1221 goes to the report; the caller still gets its output
  # shellcheck disable=SC2329 # called by logged_gesture
  fails() { echo "1 2"; echo "gesture: #1221: the system took the release 412 ms late" >&2; return 0; }
  wrapper_status() (
    work="$scratch" tap="$scratch/w.tap" clicks="$scratch/w-clicks.tsv" stuck_clicks="$scratch/stuck.txt"
    last_check=x last_prompt=down last_gesture=x gesture_bin=fails
    # shellcheck disable=SC2329 # these are called by logged_gesture
    { rw() { echo "pointer 1 2 left up"; }; desktop_prompt() { echo down; }; front_app() { echo x; }; window_at() { echo x; }; }
    eval "$(sed -n '/^logged_gesture() {/,/^}/p' "$root/scripts/rig-live.sh")"
    logged_gesture dock 1
  )
  : > "$scratch/w.tap"
  [ "$(wrapper_status 2> /dev/null)" = "1 2" ] && grep -qxF '#   #1221: the system took the release 412 ms late: dock 1' "$scratch/w.tap"
)
expect 0 "#1221: a release the system took late is in the report" gesture_said
status_kept() { local got=0; wrapper_status || got=$?; [ "$got" = 4 ]; }
expect 0 "#1221: a click that was not posted is told to its caller" status_kept
wrapper_misses() { : > "$scratch/missed.txt"; missed_clicks="$scratch/missed.txt" wrapper_status 2> /dev/null; grep -q '^click 1 2 ended with 4' "$scratch/missed.txt"; }
expect 0 "a click whose gesture failed is a missed one, whatever its caller does with the status" wrapper_misses
# shellcheck disable=SC2016 # the script's own words, written as is
start_click_checked() { [ "$(grep -cxF 'report_check click_at_start_lets_go start_click_verdict "$work/start-click.txt"' "$1")" = 1 ]; }
expect 0 "#1221: how the click in a start ended is a check, reported once" start_click_checked "$root/scripts/rig-live.sh"
# The run's exit line, from that click's word on.
start_click_exit() { # <word> <want>
  (
    tap="$scratch/sce.tap" work="$scratch/sce" stuck_clicks="" failures=0
    mkdir -p "$work"
    echo "$1" > "$work/start-click.txt"
    echo "# live" > "$tap"
    echo live::click_at_start_lets_go > "$scratch/sce.txt"
    eval "$(grep '^report_check click_at_start_lets_go ' "$root/scripts/rig-live.sh")" > /dev/null
    live_close "$scratch/sce.txt" > /dev/null
    [ "$(tail -1 "$tap")" = "$2" ] && grep -q '^#   #1221: ' "$tap"
  )
}
expect 0 "#1221: a click in a start that let go leaves the run green" start_click_exit up "# exit 0"
for word in late lost untaken; do
  expect 0 "#1221: a click in a start that ended '$word' makes the run red" start_click_exit "$word" "# exit 1"
done
printf 'live::one\nlive::two\n' > "$scratch/checks-sc.txt"
printf '# live\n#   #1221: 1 click, 1 stuck\nok one\nnot ok two\n' > "$scratch/sc1.tap"
printf '# live\n#   #1221: 1 click, 0 stuck\nok one\nok two\n' > "$scratch/sc2.tap"
both_said() { [ "$(merge_reports "$scratch/checks-sc.txt" "$scratch/sc1.tap" "$scratch/sc2.tap" | tail -3 | tr '\n' '|')" = "#   #1221, first try: 1 click, 1 stuck|#   #1221, retry: 1 click, 0 stuck|# exit 0|" ]; }
expect 0 "#1221: a stuck click in a start stays in the merged report beside the retry's" both_said
# Runs 2b, 2c, 2e, 2f and 2h: the wait comes after the app is up and before their first real click.
# shellcheck disable=SC2016 # written as is
waits_before() { # <rig-live.sh> <from: a line's words> <the first click's words>
  awk -v from="$2" -v click="$3" '
    index($0, from) { on = 1 }
    on && index($0, "sleep \"$SETTLED_S\"") { waited = 1 }
    on && index($0, click) { exit !waited }
    END { if (!waited) exit 1 }' "$1"
}
# shellcheck disable=SC2016 # written as is
for run in '2c|start_app run2c-auto|    front' '2b|start_app dock|dock_open=$(home_came_back dock)' '2e|start_app ask-box|click_hyper "run 2e"' '2h|start_app panel6-sized|    front' '2h (idle)|start_app panel6-idle|    front' '2f|start_app flick|"$gesture" title "$pid"'; do
  IFS='|' read -r name from click <<< "$run"
  expect 0 "#1221: run $name clicks only on a settled app" waits_before "$root/scripts/rig-live.sh" "$from" "$click"
  grep -vF 'sleep "$SETTLED_S"' "$root/scripts/rig-live.sh" > "$scratch/no-wait.sh"
  expect 1 "#1221: run $name without its wait is caught" waits_before "$scratch/no-wait.sh" "$from" "$click"
done
hover_status_none() { local got=0; hover_verdict "$scratch/no-hover" > /dev/null 2>&1 || got=$?; [ "$got" = 3 ]; }
expect 0 "AC-8: no tree after a click on Hyper is not measured" hover_status_none

# --- Spec 1049 slice 3 (AC-8, 5.4, 5.6): the panel's keys (menu_keys_verdict, on made-up files) --
# menu_keys_files <folder> [fault]: what rig-live.sh keeps for a run where every step happened;
# a fault changes one of them as that step failing would.
menu_keys_files() {
  local d=$1 row='{"depth":2,"id":"row:mail:14","selected":false,"frame":[520,340,400,28]}' more='{"depth":3,"id":"more:mail:14"}'
  local task='{"depth":2,"id":"row:task:3","selected":false,"frame":[520,312,400,28]}'
  local drawn='{"depth":2,"id":"row:mail:14","selected":true,"frame":[520,340,400,28]}'
  local menu='{"depth":0,"role":"AXMenu"}\n{"depth":1,"role":"AXMenuItem","title":"Summarise in Chat"}\n{"depth":1,"role":"AXMenuItem","title":"Open in HyperMe"}\n{"depth":1,"role":"AXMenuItem","title":"Remind me later"}\n{"depth":1,"role":"AXMenuItem","title":"Not now"}\n'
  mkdir -p "$d"
  printf '%s\n%s\n' "$task" "$row" > "$d/opened.jsonl"
  printf '%s\n%s\n%s\n' "$task" "$drawn" "$more" > "$d/selected.jsonl"
  printf '%b' "$menu" > "$d/menu.jsonl"
  printf '%s\n' "$task" > "$d/chose.jsonl"
  printf '%s\n%s\n%s\n' "$task" "$row" "$more" > "$d/undone.jsonl"
  printf '%s\n%s\n{"depth":2,"id":"click-to-choose"}\n' "$task" "$row" > "$d/letgo.jsonl"
  printf '%b' "$menu" > "$d/menu2.jsonl"
  printf '{"error":"no menu is open"}\n' > "$d/menu-after-escape.jsonl"
  printf '%s\n%s\n%s\n' "$task" "$row" "$more" > "$d/after-escape.jsonl"
  printf 'keydown code=0\n' > "$d/keys.txt"
  printf '%s\n%s\n' "$task" "$row" > "$d/third.jsonl"
  printf 'keydown code=36\n' > "$d/passed.txt"
  printf '{"error":"no menu is open"}\n' > "$d/menu-passed.jsonl"
  case "${2:-}" in
    selected_at_open) printf '%s\n' "$more" >> "$d/opened.jsonl" ;;
    no_select) printf '%s\n%s\n' "$task" "$row" > "$d/selected.jsonl" ;;
    no_menu) printf '{"error":"no menu is open"}\n' > "$d/menu.jsonl" ;;
    not_hidden) cp "$d/opened.jsonl" "$d/chose.jsonl" ;;
    not_undone) printf '%s\n' "$task" > "$d/undone.jsonl" ;;
    no_menu2) rm "$d/menu2.jsonl" ;;
    menu_stays) printf '%b' "$menu" > "$d/menu-after-escape.jsonl" ;;
    panel_closed) printf '{"error":"no window titled Quick panel"}\n' > "$d/after-escape.jsonl" ;;
    leaked) printf 'keydown code=0\nkeydown code=125\n' > "$d/keys.txt" ;;
    letter_swallowed) : > "$d/keys.txt" ;;
    letter_twice) printf 'keydown code=0\nkeydown code=0\n' > "$d/keys.txt" ;;
    no_keys_log) rm "$d/keys.txt" ;;
    not_passed) : > "$d/passed.txt" ;;
    passed_twice) printf 'keydown code=36\nkeydown code=36\n' > "$d/passed.txt" ;;
    menu_on_nothing) printf '%b' "$menu" > "$d/menu-passed.jsonl" ;;
    click_at_open) printf '{"depth":2,"id":"click-to-choose"}\n' >> "$d/opened.jsonl" ;;
    click_when_selected) printf '{"depth":2,"id":"click-to-choose"}\n' >> "$d/selected.jsonl" ;;
    no_letgo) printf '%s\n%s\n' "$task" "$row" > "$d/letgo.jsonl" ;;
    no_letgo_read) rm "$d/letgo.jsonl" ;;
    nomail) sed -i.bak 's/row:mail:14/row:task:14/' "$d/opened.jsonl" ;;
    not_drawn) printf '%s\n%s\n%s\n' "$task" "$row" "$more" > "$d/selected.jsonl" ;;
    two_drawn) printf '%s\n%s\n%s\n' "${task/false/true}" "$drawn" "$more" > "$d/selected.jsonl" ;;
    drawn_at_open) printf '%s\n%s\n' "$task" "$drawn" > "$d/opened.jsonl" ;;
    drawn_after_letgo) printf '%s\n%s\n{"depth":2,"id":"click-to-choose"}\n' "$task" "$drawn" > "$d/letgo.jsonl" ;;
  esac
}
menu_keys_status() { # <want status> [fault]
  local got=0
  rm -rf "$scratch/menu-keys"
  menu_keys_files "$scratch/menu-keys" "${2:-}"
  menu_keys_verdict "$scratch/menu-keys" > "$scratch/menu-keys.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "AC-8: real ↓, ⇧↵, ↓ ↓ ↓ ↓ ↵, ⌘Z and Esc on the panel, none in the fixture, ⇧↵ with nothing selected in it, is ok" menu_keys_status 0
for fault in selected_at_open no_select no_menu not_hidden not_undone no_menu2 menu_stays panel_closed leaked not_passed passed_twice menu_on_nothing click_at_open click_when_selected no_letgo no_letgo_read letter_swallowed letter_twice no_keys_log nomail not_drawn two_drawn drawn_at_open drawn_after_letgo; do
  expect 0 "AC-8: the panel's keys with '$fault' is red" menu_keys_status 1 "$fault"
done
menu_keys_none() { local got=0; menu_keys_verdict "$scratch/no-menu-keys" > /dev/null 2>&1 || got=$?; [ "$got" = 3 ]; }
expect 0 "AC-8: no tree after a click on Hyper is not measured (the panel's keys)" menu_keys_none
# --- Spec 1049 slice 5 (AC-9, AC-10, #1107, 5.4, 5.5): run 2e's verdicts, on made-up folders -----
# good_folder <check> <folder>: what a passing run 2e keeps for that check; each case breaks one
# thing in a fresh copy.
s5_state() { printf 'state t active=%s key=%s front=1 responder=text sel=%s text=%s secure=0\n' "$1" "$2" "$3" "$4"; }
s5_secure() { printf 'state t active=1 key=1 front=1 responder=secure sel=none text=0 secure=%s secureinput=%s\n' "$1" "${2:-1}"; }
# live_side <440 by the second> <880 by the second>: what tones.py says of a file of 33 s.
live_side() { echo "{\"seconds\":33.0,\"with\":{\"880\":\"$2\",\"440\":\"$1\",\"1320\":\"000000000000000000000000000000000\",\"660\":\"000000000000000000000000000000000\"},\"other\":\"000000000000000000000000000000000\"}"; }
live_ten() { for _ in 1 2 3 4 5 6 7 8 9 10; do echo "$1"; done; } # <ms>: ten dictations of it
# live_folder <folder>: a run that had its permissions to the end.
live_folder() { echo yes > "$1/bundle.txt"; printf 'ready none\nstarted none\nend none\n' > "$1/looks.txt"; }
# live_mac_loses [them|heard]: in a good folder, the call's sound gone for good after 12.3 s, with the break of all
# sound heard as neither tone in that second: in both recordings, or in that one alone.
live_mac_loses() {
  local n
  for n in ${1:-them heard}; do
    live_side 001111111111100000000000000000000 000000000000000000000000000000000 \
      | sed 's/"other":"0*"/"other":"000000000000100000000000000000000"/' > "$n.json"
  done
  sed -i.b 's/"other":"0*"/"other":"000000000000110000000000000000000"/' me.json
  if [ $# = 0 ]; then echo '{"both": true, "them": 12.3, "heard": 12.1, "wrong": []}'; else echo '{"both": false, "them": 12.3, "wrong": []}'; fi > lost.json
}
# live_mac_repaired: in a good folder, a break at 12.3 s and one at 25.6 s, after which HyperMe had the call's sound
# back: a digit missing in its file, and the breaks heard as neither tone in both, beside a dictation's edge.
live_mac_repaired() {
  live_side 001111111111011111111111111111110 000000000000000000000000000000000 \
    | sed 's/"other":"0*"/"other":"000000000000110000000000011000000"/' > them.json
  sed -i.b 's/"other":"0*"/"other":"000000000000100000100000010000000"/' me.json
  echo '{"both": false, "wrong": [], "repaired": [[12.3, 13.1], [25.6, 26.4]], "seconds": [12, 13, 25, 26]}' > lost.json
}
good_folder() {
  local d=$2 n
  rm -rf "$d"
  mkdir -p "$d"
  printf '{"id":"tab:todo","value":1,"frame":[0,0,60,20]}\n{"id":"ask","role":"AXTextField","value":"","frame":[0,300,300,30]}\n' > "$d/opened.jsonl"
  case "$1" in
    meetcard)
      echo yes > "$d/started"
      for n in typed dictated returned; do
        echo '{"state":"Asked","card":"Transcribe","recording":false,"open":false,"asked":4}' | tee "$d/$n-before.json" > "$d/$n-after.json"
        echo 1 > "$d/$n-sent"
        echo 'keydown code=36' > "$d/$n-keys.txt"
      done
      echo 2 > "$d/typed-sent"
      printf 'keydown code=36\nkeydown code=36\n' > "$d/typed-keys.txt"
      echo pasted > "$d/outcome.txt"
      echo '{"state":"Recording","card":null,"recording":true,"open":true,"asked":6}' > "$d/yes-after.json"
      : > "$d/yes-keys.txt"
      echo '{"state":"Closing","card":"CallEnded","recording":true,"open":true,"asked":6}' | tee "$d/ended-before.json" > "$d/ended-after.json"
      printf 'keydown code=36\nkeydown code=53\n' > "$d/ended-keys.txt"
      echo '{"state":"Idle","card":null,"recording":false,"open":false,"meeting":null}' > "$d/ended-closed.json" ;;
    realfreeze)
      live_folder "$d"; echo yes > "$d/started"
      echo '{"open": 22.1, "others": ["com.brave.Browser"]}' > "$d/recording.json"
      echo "1500.100 1500.305" > "$d/held.txt"
      for n in 1 2 3 4 5 6 7 8 9 10; do echo yes; done > "$d/sign.txt"
      echo "after none" > "$d/asked.txt"
      echo '{"recording":true,"meeting":"1"}' > "$d/after.json"
      echo '{"bit": true, "swaps": 1, "back": 0.71, "holes": [[10.2, 10.9]], "wrong": []}' > "$d/lost.json"
      ;;
    streams)
      live_folder "$d"; echo yes > "$d/started"
      : > "$d/own-sound"; : > "$d/ended-card"; : > "$d/started-again"
      for n in alone closed; do : > "$d/$n-card"; : > "$d/$n-gone"; echo "0 0" > "$d/$n-kept"; done
      for n in alone closed after-32 killed-after held-after; do echo '{"open": 0.0, "others": ["com.brave.Browser"]}' > "$d/$n.json"; done
      for n in recording killed-before held-before; do echo '{"open": 31.2, "others": ["com.brave.Browser"]}' > "$d/$n.json"; done
      echo '{"open": 4.9, "others": ["com.brave.Browser"]}' > "$d/held-closing.json"
      echo 33.4 > "$d/yes-to-end"
      live_side 000000000000000000000000000000000 011111111111000000111111111111110 > "$d/me.json"
      live_side 001111111111111111111111111111110 000000000000000000000000000000000 | tee "$d/heard.json" > "$d/them.json"
      echo '{"both": false, "why": "none was lost", "repaired": [], "seconds": [], "wrong": []}' > "$d/lost.json"
      printf 'false\ntrue\ntrue\nfalse\n' > "$d/mute-without.txt"
      for n in 1 2 3 4 5 6; do echo false; done > "$d/mute-inside.txt"
      echo pasted > "$d/dictated.txt"
      echo '{"recording":false,"meeting":null}' > "$d/ended.json"
      echo '{"recording":true,"meeting":"1"}' > "$d/held.json"; : > "$d/held-asked"
      echo "me.wav them.wav" > "$d/files"
      echo 2 > "$d/late-tones"
      ;;
    reallock)
      live_folder "$d"; echo yes > "$d/started"; echo yes > "$d/locked"; echo 1 > "$d/rows"
      echo '{"open": 11.2, "others": ["com.brave.Browser"]}' > "$d/recording.json"
      echo '{"open": 1.0, "others": ["com.brave.Browser"]}' > "$d/lock-before.json"
      echo '{"open": 0.0, "others": ["com.brave.Browser"]}' > "$d/after-lock.json"
      echo '{"recording":false,"meeting":null}' > "$d/ended.json"
      ;;
    realbudgets)
      live_folder "$d"; echo yes > "$d/started"; echo yes > "$d/whole"
      echo '{"open": 1199.0, "others": ["com.brave.Browser"]}' > "$d/recording.json"
      for n in before inside after; do live_ten 40 > "$d/$n-key.txt"; live_ten 300 > "$d/$n-text.txt"; done
      printf 'idle 90000\nminute-5 100000\nminute-20 104000\nafter 92000\n' > "$d/memory.txt"
      printf 'idle 0.10\ninside 5.10\nafter 0.10\n' > "$d/cpu.txt"
      ;;
    meetsign)
      echo yes | tee "$d/started" "$d/sign-none" "$d/sign-gone" "$d/icon-gone" > "$d/window-over"
      echo hidden > "$d/hyper"
      echo fullscreen > "$d/fullscreen.txt"
      for n in window full; do
        echo '{"state":"Recording","recording":true,"open":true}' | tee "$d/$n.json" > "$d/$n-after.json"
        echo yes | tee "$d/$n-over" > "$d/$n-opened"
        echo 400 > "$d/$n-reds"
        echo red > "$d/$n-icon"
        echo 'keydown code=53' > "$d/$n-keys.txt"
        s5_state 1 1 4,0 4 | tee "$d/$n.state" > "$d/$n-clicked.state"
      done
      echo '{"state":"Idle","recording":false,"open":false}' > "$d/end.json" ;;
    asks)
      : > "$d/asked"
      echo yes > "$d/clicked-1"
      echo yes > "$d/clicked-2"
      echo yes > "$d/clicked-3"
      echo yes > "$d/clicked-back"
      for n in start:4 unclicked:6 answered:6 next:7 back:7 left:8 after:9; do s5_state 1 1 0,0 "${n#*:}" > "$d/${n%:*}.state"; done
      : > "$d/told-unclicked.txt"
      printf '%s\n' '["AskUserQuestion",true,"Your questions have been answered: {\"Which day suits you?\":\"Monday\"}"]' > "$d/told-answered.txt"
      cp "$d/told-answered.txt" "$d/told-next.txt"
      cp "$d/told-answered.txt" "$d/told-left.txt"
      cp "$d/told-answered.txt" "$d/told-after.txt"
      echo '["mcp__own__look",true,"ran with {}"]' >> "$d/told-after.txt"
      ;;
    esc)
      : > "$d/ran"
      echo > "$d/why.txt"
      printf 'keydown code=9\nkeydown code=53\n' > "$d/keys.txt"
      ;;
    page)
      : > "$d/ran"
      echo > "$d/why.txt"
      printf '%s\n' 31 90 48 40 62 > "$d/key.txt"
      ;;
    focus)
      for n in before open keys after; do s5_state 1 1 4,0 4 > "$d/$n.state"; done
      echo yes > "$d/gone"
      : > "$d/keys.txt"
      ;;
    release)
      printf 'keydown code=0\nkeydown code=125\n' > "$d/keys.txt"
      printf '{"id":"click-to-choose","value":"Click to choose"}\n' > "$d/letgo.jsonl"
      ;;
    digits)
      echo yes | tee "$d/started" > "$d/kept"
      for n in before letter; do echo '"Task 1 Back now Open Today Later Close Click to confirm"' > "$d/$n.txt"; done
      echo '"Task 1 Back now 1 In 30 minutes 2 In 1 hour Back"' > "$d/opened.txt"
      echo 'keydown code=19' > "$d/before-keys.txt"
      printf 'keydown code=0\nkeydown code=19\n' > "$d/letter-keys.txt"
      : > "$d/opened-keys.txt"
      : > "$d/taken-keys.txt"
      echo 3608 > "$d/moved"
      ;;
    pick | elsewhere)
      echo yes | tee "$d/started" "$d/clicked" > "$d/kept"
      echo '"Task 3 Back now 1 In 30 minutes 2 In 1 hour Back"' > "$d/opened.txt"
      echo '"Task 4 Back now Open Today Later Close Click to confirm"' > "$d/after.txt"
      s5_state 1 1 0,0 4 > "$d/before.state"
      s5_state 1 1 4,0 4 > "$d/after.state"
      echo 3612 > "$d/moved"
      ;;
    undo)
      echo yes | tee "$d/started" "$d/held" "$d/kept" > "$d/up"
      echo pasted > "$d/outcome.txt"
      echo 'keydown code=6' > "$d/after-keys.txt"
      ;;
    pointer)
      echo yes | tee "$d/started" "$d/held" "$d/stopped" "$d/kept" "$d/up" > "$d/left"
      echo '"Put off to 16:50 Undo Close Click to confirm"' > "$d/on.txt"
      echo 'keydown code=6' > "$d/on-keys.txt"
      echo 10 > "$d/still"
      ;;
    remind)
      printf '{"id":"row:task:3"}\n' | tee -a "$d/opened.jsonl" "$d/undone.jsonl" > "$d/restored.jsonl"
      printf '{"role":"AXMenuItem","title":"In 1 hour · 11:30"}\n' | tee "$d/menu.jsonl" > "$d/menu2.jsonl"
      printf '{"id":"row:task:3"}\n{"id":"back:task:3","value":"11:30"}\n' > "$d/put.jsonl"
      printf '{"id":"row:task:3"}\n{"id":"back:task:3","value":"Thu 24, 09:00"}\n' > "$d/thursday.jsonl"
      printf '{"id":"ask","value":"","focused":true}\n' > "$d/field.jsonl"
      printf '{"id":"ask","value":"thursday","focused":true}\n' > "$d/typed.jsonl"
      : > "$d/keys.txt"
      ;;
    first | dictation)
      echo yes > "$d/started"
      for n in alone keyed after; do
        echo '"Call 0 in 2 min Join Click to confirm"' > "$d/$n.txt"
        printf 'keydown code=36\nkeydown code=53\n' > "$d/$n-keys.txt"
      done
      echo pasted > "$d/outcome.txt"
      echo 0 > "$d/early"
      echo 1 > "$d/joined"
      : > "$d/taken-keys.txt"
      ;;
    box)
      printf '{"id":"tab:todo","value":1}\n{"id":"ask","value":"","focused":true}\n' > "$d/focused.jsonl"
      printf '{"id":"tab:todo","value":1}\n{"id":"ask","value":"aa","focused":true}\n' > "$d/typed.jsonl"
      for n in chat tab cmd4; do printf '{"id":"tab:chat","value":1}\n{"id":"ask","value":"aa","focused":true}\n' > "$d/$n.jsonl"; done
      printf '{"id":"tab:chat","value":1}\n{"id":"ask","value":"aa","focused":false}\n' > "$d/released.jsonl"
      s5_state 1 1 4,0 4 > "$d/released.state"
      echo yes > "$d/gone"
      : > "$d/keys.txt"
      for n in 1 2 3; do printf '{"id":"ask","value":"aa","focused":true}\n' > "$d/cycle-$n.jsonl"; done
      ;;
    escape)
      printf '{"id":"ask","value":"","focused":true}\n' > "$d/opened.jsonl"
      s5_state 1 1 4,0 4 > "$d/before.state"
      s5_state 1 1 5,0 5 > "$d/after.state"
      printf 'keydown code=0\n' > "$d/keys.txt"
      ;;
    held)
      for n in held-caret held-selection held-click held-repeat held-secure; do
        mkdir -p "$d/$n"
        cp "$d/opened.jsonl" "$d/$n/opened.jsonl"
        echo yes > "$d/$n/gone"
        printf aaa | tee "$d/$n/value-before.txt" > "$d/$n/value-after.txt"
        : > "$d/$n/keys.txt"
        printf 'keydown code=49\n' > "$d/$n/plain.txt"
        echo '[{"what":"placed"},{"what":"closed"}]' > "$d/$n/panel-log.json"
      done
      mkdir -p "$d/held-base"
      cp "$d/opened.jsonl" "$d/held-base/opened.jsonl"
      s5_state 1 1 3,0 3 | tee "$d/held-caret/before.state" > "$d/held-caret/after.state"
      s5_state 1 1 0,2 3 | tee "$d/held-selection/before.state" > "$d/held-selection/after.state"
      s5_state 1 1 3,0 3 | tee "$d/held-click/before.state" > "$d/held-click/after.state"
      s5_state 1 1 3,0 3 | tee "$d/held-repeat/before.state" > "$d/held-repeat/after.state"
      printf 'keydown code=49\n' > "$d/held-caret/shift.txt"
      echo no > "$d/held-caret/shift-panel"
      s5_secure 3 | tee "$d/held-secure/before.state" > "$d/held-secure/after.state"
      ;;
    outside)
      echo yes > "$d/gone"
      s5_state 1 1 0,0 5 > "$d/after.state"
      ;;
    ways)
      for n in shortcut drag hidden draft returned; do
        mkdir -p "$d/$n"
        cp "$d/opened.jsonl" "$d/$n/opened.jsonl"
        echo yes | tee "$d/$n/gone" > "$d/$n/back"
        s5_state 1 1 0,0 5 > "$d/$n/after.state"
      done
      ;;
    again)
      for n in 1 3 5 7; do echo "$n window=yes rust=true hyper=true"; done > "$d/rounds.txt"
      for n in 2 4 6 8; do echo "$n window=no rust=false hyper=false"; done >> "$d/rounds.txt"
      echo yes > "$d/gone"
      printf '{"id":"ask","value":"","focused":true}\n' > "$d/box.jsonl"
      s5_state 1 1 0,0 5 > "$d/before.state"
      s5_state 1 1 1,0 6 > "$d/after.state"
      ;;
  esac
}
# s5_case <want 0|1|3> <name> <check> <verdict> [<shell that breaks the folder, in it>]
s5_case() {
  local want=$1 name=$2 check=$3 verdict=$4 d="$scratch/s5-$3" got=0
  good_folder "$check" "$d"
  if [ -n "${5:-}" ]; then (cd "$d" && eval "$5"); fi
  "$verdict" "$d" > "$scratch/s5.out" 2>&1 || got=$?
  if [ "$got" = "$want" ]; then pass "$name"; else fail "$name (status $got; it said: $(tr '\n' ' ' < "$scratch/s5.out" | head -c 300))"; fi
}
s5_case 0 "AC-9: the fixture keeps the focus and its caret, and the panel's keys never reach it" focus panel_focus_stays_verdict
s5_case 3 "AC-9: no panel opened is not measured" focus panel_focus_stays_verdict 'rm opened.jsonl'
s5_case 1 "AC-9: the fixture not key while the panel is open is red" focus panel_focus_stays_verdict "s5_state 1 0 4,0 4 > open.state"
s5_case 1 "AC-9: the fixture not active after the keys is red" focus panel_focus_stays_verdict "s5_state 0 1 4,0 4 > keys.state"
s5_case 1 "AC-9: the fixture's caret moved is red" focus panel_focus_stays_verdict "s5_state 1 1 0,0 4 > after.state"
s5_case 1 "AC-9: a ↓ that reached the fixture is red" focus panel_focus_stays_verdict "echo 'keydown code=125' > keys.txt"
s5_case 1 "AC-9: a ↵ that reached the fixture is red" focus panel_focus_stays_verdict "echo 'keydown code=36' > keys.txt"
s5_case 1 "AC-9: an Esc that reached the fixture is red" focus panel_focus_stays_verdict "echo 'keydown code=53' > keys.txt"
s5_case 1 "AC-9: no log of the fixture's keys is red" focus panel_focus_stays_verdict 'rm keys.txt'
s5_case 1 "AC-9: no state line before is red" focus panel_focus_stays_verdict ': > before.state'

expect 0 "early Enter: the app's at first, a click adds it, the card's later" early_enter_verdict "280 click 1 0" 1 "1240 added 0 1"
expect 1 "early Enter: an event added by it is red" early_enter_verdict "280 added 0 1" 1 "1240 added 0 1"
expect 1 "early Enter: one that nobody got is red" early_enter_verdict "280 click 0 0" 1 "1240 added 0 1"
expect 1 "early Enter: a card that keeps its keys after it is red" early_enter_verdict "280 other 1 0" 1 "1240 added 0 1"
expect 1 "early Enter: a card that a click does not confirm is red" early_enter_verdict "280 click 1 0" 0 "1240 added 0 1"
expect 1 "early Enter: a card never clicked is red" early_enter_verdict "280 click 1 0" "" "1240 added 0 1"
expect 1 "early Enter: a card that never takes Enter is red" early_enter_verdict "280 click 1 0" 1 "1240 click 1 0"
expect 1 "early Enter: no later card is red" early_enter_verdict "280 click 1 0" 1 ""
expect 1 "early Enter: one sent too late is not green" early_enter_verdict "430 added 0 1" 1 "1240 added 0 1"
expect 1 "early Enter: no card at all is not green" early_enter_verdict "" "" ""
expect 0 "early number: the app's at first, the card's later" early_number_verdict "280 click 1" "1240 chosen 0"
expect 1 "early number: a choice made by it is red" early_number_verdict "280 chosen 0" "1240 chosen 0"
expect 1 "early number: one that nobody got is red" early_number_verdict "280 click 0" "1240 chosen 0"
expect 1 "early number: a card that never takes it is red" early_number_verdict "280 click 1" "1240 click 1"
expect 1 "early number: no later card is red" early_number_verdict "280 click 1" ""
expect 1 "early number: one sent too late is not green" early_number_verdict "430 chosen 0" "1240 chosen 0"

s5_case 0 "1293 AC-4: each stray ↵ reached the fixture and the card's own did not" meetcard meeting_return_verdict
s5_case 3 "1293 AC-4: an app that did not start is not measured" meetcard meeting_return_verdict 'rm started'
for n in typed dictated returned; do
  s5_case 1 "1293 AC-4: a ↵ that the card kept is red ($n)" meetcard meeting_return_verdict ": > $n-keys.txt"
  s5_case 1 "1293 AC-4: a ↵ that began a meeting is red ($n)" meetcard meeting_return_verdict "cp yes-after.json $n-after.json"
  s5_case 1 "1293 AC-4: a stream asked for and let go is red ($n)" meetcard meeting_return_verdict "sed -i.b s/:4}/:6}/ $n-after.json"
  s5_case 1 "1293 AC-4: a ↵ with no card up is red ($n)" meetcard meeting_return_verdict "cp ended-closed.json $n-before.json"
  s5_case 1 "1293 AC-4: no ↵ sent is red ($n)" meetcard meeting_return_verdict "echo 0 > $n-sent; : > $n-keys.txt"
  s5_case 1 "1293 AC-4: nothing read is red ($n)" meetcard meeting_return_verdict "rm $n-before.json $n-after.json"
done
s5_case 1 "1293 AC-4: a dictation that was not pasted is red" meetcard meeting_return_verdict 'echo copied > outcome.txt'
s5_case 1 "1293 AC-4: a card that takes no ↵ at all is red, since the rest then proves nothing" meetcard meeting_return_verdict 'cp typed-after.json yes-after.json'
s5_case 1 "1293 AC-4: the card's own ↵ in the fixture too is red" meetcard meeting_return_verdict 'cp typed-keys.txt yes-keys.txt'
s5_case 1 "1293 AC-4: Call ended kept its ↵ is red" meetcard meeting_return_verdict "echo 'keydown code=53' > ended-keys.txt"
s5_case 1 "1293 AC-4: Call ended kept its Esc is red" meetcard meeting_return_verdict "echo 'keydown code=36' > ended-keys.txt"
s5_case 1 "1293 AC-4: a ↵ that kept the recording going is red" meetcard meeting_return_verdict 'cp yes-after.json ended-after.json'
s5_case 1 "1293 AC-4: no Call ended is red" meetcard meeting_return_verdict 'cp yes-after.json ended-before.json'
s5_case 1 "1293 AC-4: a meeting that never closed is red" meetcard meeting_return_verdict 'cp yes-after.json ended-closed.json'

# #1630: the meetings with real streams, on the files of a run that went well, and with each fault.
# Each check without its permissions, or with macOS asking on the screen: not measured.
while read -r folder verdict; do
  s5_case 3 "#1630: no bundle is not measured ($verdict)" "$folder" "$verdict" 'rm bundle.txt'
  s5_case 3 "#1630: a bundle that did not hear is not measured ($verdict)" "$folder" "$verdict" 'echo "440 Hz was not heard" > bundle.txt'
  s5_case 3 "#1630: a question on the screen is not measured ($verdict)" "$folder" "$verdict" 'printf "started macOS asks for a permission: 1 questions, 0 warnings\nend none\n" > looks.txt'
  s5_case 3 "#1630: a screen that could not be read is not measured ($verdict)" "$folder" "$verdict" "printf \"started none\nend could not be read: '' and ''\n\" > looks.txt"
  s5_case 3 "#1630: nobody looked at the end is not measured ($verdict)" "$folder" "$verdict" 'echo "started none" > looks.txt'
  s5_case 3 "#1630: nobody looked at all is not measured ($verdict)" "$folder" "$verdict" 'rm looks.txt'
done << 'LIST'
streams nothing_before_yes_verdict
streams own_file_verdict
streams dictation_inside_verdict
streams after_hang_up_verdict
streams killed_recording_verdict
realfreeze lost_sound_verdict
reallock lock_ends_verdict
realbudgets meeting_budgets_verdict
LIST
s5_case 0 "1293 AC-3: nothing before the yes" streams nothing_before_yes_verdict
s5_case 3 "1293 AC-3: an app that did not start is not measured" streams nothing_before_yes_verdict 'rm started'
s5_case 1 "1293 AC-3: a recording the witness did not see is red" streams nothing_before_yes_verdict 'echo "{\"open\": 0.0, \"others\": [\"com.brave.Browser\"]}" > recording.json'
for n in alone closed; do
  s5_case 1 "1293 AC-3: a stream before the yes is red ($n)" streams nothing_before_yes_verdict "echo '{\"open\": 0.2, \"others\": [\"com.brave.Browser\"]}' > $n.json"
  s5_case 1 "1293 AC-3: a witness that saw nobody is red ($n)" streams nothing_before_yes_verdict "echo '{\"open\": 0.0, \"others\": []}' > $n.json"
  s5_case 1 "1293 AC-3: no answer of the witness is red ($n)" streams nothing_before_yes_verdict ": > $n.json"
  s5_case 1 "1293 AC-3: a file before the yes is red ($n)" streams nothing_before_yes_verdict "echo '1 0' > $n-kept"
  s5_case 1 "1293 AC-3: a row before the yes is red ($n)" streams nothing_before_yes_verdict "echo '0 1' > $n-kept"
  s5_case 1 "1293 AC-3: files that could not be counted are red ($n)" streams nothing_before_yes_verdict "echo ' 0' > $n-kept"
  s5_case 1 "1293 AC-3: no card is red ($n)" streams nothing_before_yes_verdict "rm $n-card"
  s5_case 1 "1293 AC-3: a card that stays is red ($n)" streams nothing_before_yes_verdict "rm $n-gone"
done
s5_case 1 "1293 AC-3: sound from before the yes in the file is red" streams nothing_before_yes_verdict 'echo 20 > yes-to-end'
s5_case 1 "1293 AC-3: a file that cannot be read is red" streams nothing_before_yes_verdict ': > them.json'
s5_case 0 "1293 AC-35: each tone in its own file" streams own_file_verdict
s5_case 3 "1293 AC-35: no sound of HyperMe's own is not measured" streams own_file_verdict 'rm own-sound'
s5_case 1 "1293 AC-35: the call's tone in the user's file is red" streams own_file_verdict 'live_side 000111111111000000111111111111110 000000000000111111000000000000000 > me.json'
s5_case 1 "1293 AC-35: the user's tone in the call's file is red" streams own_file_verdict 'live_side 000001111111111111111111111111110 011111111111111111111111111111110 > them.json'
s5_case 1 "1293 AC-35: a silent file is red" streams own_file_verdict 'live_side 000000000000000000000000000000000 000000000000000000000000000000000 > them.json'
s5_case 1 "1293 AC-35: a sound that is neither tone is red" streams own_file_verdict 'sed -i.b "s/\"other\":\"0*\"/\"other\":\"000000000000110000000000000000000\"/" them.json'
s5_case 1 "1293 AC-35: a file that cannot be read is red" streams own_file_verdict ': > me.json'
# A hosted Mac that itself loses the call's sound, for HyperMe and for the program beside it alike.
s5_case 3 "#1630: AC-35: the call's sound lost by both at once is not measured" streams own_file_verdict 'live_mac_loses'
s5_case 1 "#1630: AC-35: lost by HyperMe alone is red" streams own_file_verdict 'live_mac_loses them'
s5_case 1 "#1630: AC-35: with no comparison of the two it is red" streams own_file_verdict 'live_mac_loses; rm lost.json'
s5_case 1 "#1630: AC-35: the other program that never had it vouches for nothing" streams own_file_verdict 'live_mac_loses; cp me.json heard.json'
s5_case 1 "#1630: AC-35: nor one that had it only at times" streams own_file_verdict 'live_mac_loses; sed -i.b s/0011111/0011011/ heard.json'
s5_case 1 "#1630: AC-35: a hole before it was lost is still red" streams own_file_verdict 'live_mac_loses; sed -i.b s/0011111/0011011/ them.json'
s5_case 1 "#1630: AC-35: the user's tone in the call's file is still red" streams own_file_verdict 'live_mac_loses; sed -i.b "s/\"880\":\"000000/\"880\":\"000011/" them.json'
s5_case 1 "#1630: AC-35: the call's tone in the user's file is still red" streams own_file_verdict 'live_mac_loses; sed -i.b "s/\"440\":\"000000/\"440\":\"000011/" me.json'
s5_case 1 "#1630: AC-35: a strange sound far from the break is still red" streams own_file_verdict 'live_mac_loses; sed -i.b "s/\"other\":\"[01]*\"/\"other\":\"000000011000000000000000000000000\"/" them.json'
s5_case 1 "#1630: AC-35: a user's file with nothing in it is still red" streams own_file_verdict 'live_mac_loses; live_side 000000000000000000000000000000000 000000000000000000000000000000000 > me.json'
# Lost beside a break of all sound, and HyperMe had it back.
says_other_openings() { # <verdict> <folder kind>
  s5_case 0 "#1630: an opening again after the recording is told ($1)" "$2" "$1" 'sed -i.b "s/^{/{\"elsewhere\": [60.0], /" lost.json'
  grep -q '1 opening(s) again outside this recording, at 60' "$scratch/s5.out" || fail "#1630: it is not told ($1)"
  s5_case 3 "#1630: one from before it is a wrong clock, not measured ($1)" "$2" "$1" 'sed -i.b "s/^{/{\"elsewhere\": [60.0, -60.0], /" lost.json'
  s5_case 1 "#1630: and a red wins over it ($1)" "$2" "$1" 'sed -i.b "s/^{/{\"elsewhere\": [-60.0], /; s/\"wrong\": \[\]/\"wrong\": [\"x\"]/" lost.json'
}
says_other_openings own_file_verdict streams
says_other_openings dictation_inside_verdict streams
says_other_openings lost_sound_verdict realfreeze
# Made-up clocks, 4000 s apart: the two names are macOS's, and a Mac that never slept has both the same.
made_up_clocks() {
  local a b
  # shellcheck disable=SC2032 # only live_clock calls it here
  python3() { command python3 -I -c 'import sys, time; time.CLOCK_UPTIME_RAW, time.CLOCK_MONOTONIC_RAW = "up", "mono"; time.clock_gettime = {"up": 1000.0, "mono": 5000.0}.__getitem__; exec(sys.argv[1])' "${@: -1}"; }
  read -r a b < <(live_clock); unset -f python3
  python3 -I -c 'import sys, time; a, b = map(float, sys.argv[1:]); sys.exit(not (abs(time.time() - a - 1000) < 5 and abs(time.time() - b - 5000) < 5))' "$a" "$b"
}
expect 0 "#1630: the witness's clock first, then the one of HyperMe's log" made_up_clocks
if [ "$(uname)" = Darwin ]; then # the real ones exist only there, as the live run does
  two_clocks() { local a b; read -r a b < <(live_clock) && python3 -I -c 'import sys, time; a, b = map(float, sys.argv[1:]); sys.exit(not (abs(time.time() - a - time.clock_gettime(time.CLOCK_UPTIME_RAW)) < 5 and abs(time.time() - b - time.clock_gettime(time.CLOCK_MONOTONIC_RAW)) < 5))' "$a" "$b"; }
  expect 0 "#1630: and so with the Mac's own clocks" two_clocks
fi
says_repaired() { s5_case 0 "$1" streams "$2" 'live_mac_repaired'; grep -q '2 time(s).*12.3-13.1 s, 25.6-26.4 s' "$scratch/s5.out" || fail "$1: it does not say how many"; }
says_repaired "#1630: AC-35: two repaired deaths pass, and it says how many" own_file_verdict
says_repaired "#1630: AC-14: two repaired deaths pass, and it says how many" dictation_inside_verdict
for verdict in own_file_verdict dictation_inside_verdict; do
  s5_case 1 "#1630: what the samples have wrong is red, whatever the digits say ($verdict)" streams "$verdict" 'sed -i.b "s/\"wrong\": \[\]/\"wrong\": [\"x\"]/" lost.json'
  s5_case 1 "#1630: it is red beside a repaired death too ($verdict)" streams "$verdict" 'live_mac_repaired; sed -i.b "s/\"wrong\": \[\]/\"wrong\": [\"x\"]/" lost.json'
  s5_case 1 "#1630: a sound of the call nobody compared is red ($verdict)" streams "$verdict" ': > lost.json'
  s5_case 1 "#1630: so is an answer with no word of what is wrong ($verdict)" streams "$verdict" 'echo "{\"both\": false}" > lost.json'
done
s5_case 1 "#1630: AC-35: the user's tone in the call's file is red beside repaired deaths" streams own_file_verdict 'live_mac_repaired; sed -i.b "s/\"880\":\"000000/\"880\":\"000011/" them.json'
s5_case 1 "#1630: AC-35: a strange sound far from them is red" streams own_file_verdict 'live_mac_repaired; sed -i.b "s/\"other\":\"0000000/\"other\":\"0000110/" them.json'
s5_case 1 "#1630: AC-35: and in the user's file" streams own_file_verdict 'live_mac_repaired; sed -i.b "s/\"other\":\"0000000/\"other\":\"0000110/" me.json'
s5_case 1 "#1630: AC-14: a second missing far from them is red" streams dictation_inside_verdict 'live_mac_repaired; sed -i.b s/00111111/00110111/ them.json'
s5_case 1 "#1630: AC-14: the user's side is never excused by a repaired death" streams dictation_inside_verdict 'live_mac_repaired; live_side 000000000000000000000000000000000 011111111111000000111111101111110 > me.json'
# All sound held on purpose.
s5_case 0 "1293 AC-36: the call's sound is back after the Mac lost it" realfreeze lost_sound_verdict
s5_case 3 "1293 AC-36: a sound that was not held is not measured" realfreeze lost_sound_verdict 'echo "REFUSED: the sound is held only on a GitHub-hosted Mac" > held.txt'
s5_case 3 "1293 AC-36: held with nothing lost is not measured" realfreeze lost_sound_verdict 'echo "{\"bit\": false, \"swaps\": 0, \"back\": 0.3, \"wrong\": []}" > lost.json'
s5_case 1 "1293 AC-36: with nothing lost, a fault is still red" realfreeze lost_sound_verdict 'echo "{\"bit\": false, \"swaps\": 0, \"back\": 0.3, \"wrong\": [\"x\"]}" > lost.json'
s5_case 1 "1293 AC-36: lost and never back is red" realfreeze lost_sound_verdict 'echo "{\"bit\": true, \"swaps\": 0, \"back\": null, \"wrong\": [\"never came back\"]}" > lost.json'
s5_case 1 "1293 AC-36: back with no opening again in the log is red" realfreeze lost_sound_verdict 'echo "{\"bit\": true, \"swaps\": 0, \"back\": 0.7, \"wrong\": []}" > lost.json'
s5_case 1 "1293 AC-36: files that cannot be read are red" realfreeze lost_sound_verdict ': > lost.json'
s5_case 1 "1293 AC-36: a sign that went is red" realfreeze lost_sound_verdict 'echo "no, at 11 s" >> sign.txt'
s5_case 1 "1293 AC-36: a sign that was not looked at is red" realfreeze lost_sound_verdict ': > sign.txt'
s5_case 1 "1293 AC-36: a question of macOS after it is red" realfreeze lost_sound_verdict 'echo "after macOS asks for a permission: 1 questions, 0 warnings" > asked.txt'
s5_case 3 "1293 AC-36: a screen nobody could read after it is not measured" realfreeze lost_sound_verdict 'rm asked.txt'
s5_case 1 "1293 AC-36: a meeting that ended by it is red" realfreeze lost_sound_verdict 'echo "{\"recording\":false,\"meeting\":null}" > after.json'
s5_case 3 "#1630: AC-14: the call's sound lost by both at once is not measured" streams dictation_inside_verdict 'live_mac_loses'
s5_case 1 "#1630: AC-14: lost by HyperMe alone is red" streams dictation_inside_verdict 'live_mac_loses them'
s5_case 1 "#1630: AC-14: a hole before it was lost is still red" streams dictation_inside_verdict 'live_mac_loses; sed -i.b s/0011111/0011011/ them.json'
s5_case 1 "#1630: AC-14: a dictation that was not pasted is still red" streams dictation_inside_verdict 'live_mac_loses; echo copied > dictated.txt'
s5_case 1 "#1630: AC-14: the call muted is still red" streams dictation_inside_verdict 'live_mac_loses; echo true >> mute-inside.txt'
s5_case 1 "#1630: AC-14: the dictated words in the user's file are still red" streams dictation_inside_verdict 'live_mac_loses; live_side 000000000000000000000000000000000 011111111111111111111111111111110 > me.json'
s5_case 0 "1293 AC-14: a dictation in the middle" streams dictation_inside_verdict
s5_case 3 "1293 AC-14: a Mac that is never muted is not measured" streams dictation_inside_verdict 'sed -i.b s/true/false/ mute-without.txt'
s5_case 1 "1293 AC-14: a dictation that was not pasted is red" streams dictation_inside_verdict 'echo copied > dictated.txt'
s5_case 1 "1293 AC-14: the call muted once is red" streams dictation_inside_verdict 'echo true >> mute-inside.txt'
s5_case 1 "1293 AC-14: a mute that was not looked at is red" streams dictation_inside_verdict ': > mute-inside.txt'
s5_case 1 "1293 AC-14: a mute that could not be read is red" streams dictation_inside_verdict 'echo missing value >> mute-inside.txt'
s5_case 1 "1293 AC-14: the dictated words in the user's file are red" streams dictation_inside_verdict 'live_side 000000000000000000000000000000000 011111111111111111111111111111110 > me.json'
s5_case 1 "1293 AC-14: a user's side that does not come back is red" streams dictation_inside_verdict 'live_side 000000000000000000000000000000000 011111111111000000000000000000000 > me.json'
s5_case 1 "1293 AC-14: a call's side that stops meanwhile is red" streams dictation_inside_verdict 'live_side 011111111111000000111111111111110 000000000000000000000000000000000 > them.json'
s5_case 0 "1293 AC-6: closed after the hang-up" streams after_hang_up_verdict
s5_case 1 "1293 AC-6: no Call ended is red" streams after_hang_up_verdict 'rm ended-card'
s5_case 1 "1293 AC-6: a stream 32 s later is red" streams after_hang_up_verdict 'echo "{\"open\": 3.0, \"others\": [\"com.brave.Browser\"]}" > after-32.json'
s5_case 1 "1293 AC-6: a witness that saw nobody is red" streams after_hang_up_verdict 'echo "{\"open\": 0.0, \"others\": []}" > after-32.json'
s5_case 1 "1293 AC-6: a meeting still open is red" streams after_hang_up_verdict 'echo "{\"recording\":true,\"meeting\":\"1\"}" > ended.json'
s5_case 1 "1293 AC-6: the held sound left behind is red" streams after_hang_up_verdict 'echo "held-me.wav me.wav them.wav" > files'
s5_case 1 "1293 AC-6: words of after the hang-up in the file are red" streams after_hang_up_verdict 'sed -i.b "s/\"1320\":\"0*\"/\"1320\":\"000000000000000000000000000000011\"/" me.json'
s5_case 1 "1293 AC-6: tones of after the hang-up that were not played are red" streams after_hang_up_verdict 'echo 1 > late-tones'
s5_case 0 "1293 AC-9: killed, and its loop held" streams killed_recording_verdict
s5_case 1 "1293 AC-9: a meeting that ended by itself proves no deadline" streams killed_recording_verdict 'cp ended.json held.json'
s5_case 1 "1293 AC-9: streams closed half a second before the kill are red" streams killed_recording_verdict 'echo "{\"open\": 0.5, \"others\": [\"com.brave.Browser\"]}" > killed-before.json'
s5_case 1 "1293 AC-9: streams lost before the hold prove no deadline" streams killed_recording_verdict 'echo "{\"open\": 0.5, \"others\": [\"com.brave.Browser\"]}" > held-closing.json'
s5_case 1 "1293 AC-9: another program than the call app does not vouch for the witness" streams killed_recording_verdict 'echo "{\"open\": 0.0, \"others\": [\"\"]}" > held-after.json'
s5_case 0 "1293 AC-6: after the hang-up any other program does" streams after_hang_up_verdict 'echo "{\"open\": 0.0, \"others\": [\"\"]}" > after-32.json'
s5_case 3 "1293 AC-9: a second start that never came is not measured" streams killed_recording_verdict 'rm started-again killed-before.json killed-after.json'
s5_case 1 "1293 AC-9: nor does it hide a stream left by the loop held" streams killed_recording_verdict 'rm started-again killed-before.json killed-after.json; echo "{\"open\": 1.0, \"others\": [\"com.brave.Browser\"]}" > held-after.json'
s5_case 1 "1293 AC-9: a loop that was not held is red" streams killed_recording_verdict 'rm held-asked'
s5_case 1 "1293 AC-9: an app that did not answer while held is red" streams killed_recording_verdict ': > held.json'
for n in killed held; do
  s5_case 1 "1293 AC-9: a stream left is red ($n)" streams killed_recording_verdict "echo '{\"open\": 1.0, \"others\": [\"com.brave.Browser\"]}' > $n-after.json"
  s5_case 1 "1293 AC-9: a witness that saw nobody is red ($n)" streams killed_recording_verdict "echo '{\"open\": 0.0, \"others\": []}' > $n-after.json"
  s5_case 1 "1293 AC-9: not recording before is red ($n)" streams killed_recording_verdict "rm $n-before.json"
done
s5_case 0 "1293 AC-8: a real lock closes it" reallock lock_ends_verdict
s5_case 3 "1293 AC-8: a screen that was not locked is not measured" reallock lock_ends_verdict 'echo "macOS does not say so" > locked'
s5_case 1 "1293 AC-8: a meeting that had ended before the lock is red" reallock lock_ends_verdict 'cp after-lock.json lock-before.json'
s5_case 1 "1293 AC-8: a stream after the lock is red" reallock lock_ends_verdict 'echo "{\"open\": 9.0, \"others\": [\"com.brave.Browser\"]}" > after-lock.json'
s5_case 1 "1293 AC-8: a witness that saw nobody is red" reallock lock_ends_verdict 'echo "{\"open\": 0.0, \"others\": []}" > after-lock.json'
s5_case 1 "1293 AC-8: a meeting still open is red" reallock lock_ends_verdict 'echo "{\"recording\":true,\"meeting\":\"1\"}" > ended.json'
s5_case 1 "1293 AC-8: another that starts by itself is red" reallock lock_ends_verdict 'echo 2 > rows'
s5_case 1 "1293 AC-8: a meeting that was not recorded is red" reallock lock_ends_verdict 'rm recording.json'
s5_case 0 "1293 AC-15: within its budgets" realbudgets meeting_budgets_verdict
s5_case 3 "1293 AC-15: a meeting that ended early is not measured" realbudgets meeting_budgets_verdict 'echo no > whole'
for n in before-key inside-key after-text; do
  s5_case 3 "1293 AC-15: too few times are not measured ($n)" realbudgets meeting_budgets_verdict "echo 40 > $n.txt"
done
s5_case 3 "1293 AC-15: a memory not read is not measured" realbudgets meeting_budgets_verdict 'sed -i.b "s/minute-20.*/minute-20 /" memory.txt'
s5_case 3 "1293 AC-15: a processor not read is not measured" realbudgets meeting_budgets_verdict 'sed -i.b "/inside/d" cpu.txt'
s5_case 1 "1293 AC-15: a dictation 6 ms later is red" realbudgets meeting_budgets_verdict 'live_ten 46 > inside-key.txt'
s5_case 0 "1293 AC-15: a dictation 5 ms later is green" realbudgets meeting_budgets_verdict 'live_ten 45 > inside-key.txt'
s5_case 1 "1293 AC-15: a text after 801 ms is red" realbudgets meeting_budgets_verdict 'live_ten 801 > inside-text.txt'
s5_case 1 "1293 AC-15: over 400 MB is red" realbudgets meeting_budgets_verdict 'printf "idle 90000\nminute-5 409000\nminute-20 409601\nafter 90000\n" > memory.txt'
s5_case 1 "1293 AC-15: memory that grows is red" realbudgets meeting_budgets_verdict 'printf "idle 90000\nminute-5 100000\nminute-20 110241\nafter 90000\n" > memory.txt'
s5_case 1 "1293 AC-15: memory that stays after it is red" realbudgets meeting_budgets_verdict 'printf "idle 90000\nminute-5 100000\nminute-20 100000\nafter 95121\n" > memory.txt'
s5_case 1 "1293 AC-15: over 15% of a core is red" realbudgets meeting_budgets_verdict 'printf "idle 0.10\ninside 15.10\nafter 0.10\n" > cpu.txt'
s5_case 1 "1293 AC-15: a processor that stays busy after it is red" realbudgets meeting_budgets_verdict 'printf "idle 0.10\ninside 5.10\nafter 2.10\n" > cpu.txt'
# The lock's line in the night's report: red, not measured or missing, the night is not green.
lock_night() { # <the lock's line> <word>
  printf '# live\nok one\nok two\n# exit 0\n' > "$scratch/lock-night.tap"
  printf '# live\n%s\n' "$1" > "$scratch/lock.tap"
  : > "$scratch/lock-none.txt"
  with_lock "$scratch/lock.tap" "$scratch/lock-night.tap" \
    && [ "$(tail -1 "$scratch/lock-night.tap")" = "# exit 0" ] \
    && [ "$(night_word "$scratch/checks.txt" "$scratch/lock-night.tap" "$scratch/lock-none.txt" "")" = "$2" ]
}
expect 0 "1293 AC-8: a lock that closed the meeting leaves the night green" lock_night "ok sleep_ends_a_meeting" green
expect 0 "1293 AC-8: a red lock makes the night red" lock_night "not ok sleep_ends_a_meeting" red
expect 0 "1293 AC-8: a lock not measured is not green" lock_night "ok sleep_ends_a_meeting # SKIP not measured" red
expect 0 "1293 AC-8: a lock that said nothing makes the night red" lock_night "#   nothing" red
# `|| true` in live.yml hides how the lock's run ended, so a run that died leaves no report at all.
lock_night_without_report() {
  printf '# live\nok one\nok two\n# exit 0\n' > "$scratch/lock-night.tap"
  : > "$scratch/lock-none.txt"
  with_lock "$scratch/no-such-lock.tap" "$scratch/lock-night.tap" \
    && grep -qx "not ok sleep_ends_a_meeting" "$scratch/lock-night.tap" \
    && [ "$(night_word "$scratch/checks.txt" "$scratch/lock-night.tap" "$scratch/lock-none.txt" "")" = red ]
}
expect 0 "1293 AC-8: a lock's run that died without a report makes the night red" lock_night_without_report
# By hand, or after everything else: on no list, and each reported once.
alone_checks() {
  ! grep -qE '^live::(sleep_ends_a_meeting|meeting_budgets)$' "$here/rig/live-checks.txt" \
    && [ "$(grep -cE '^    report_check (sleep_ends_a_meeting lock_ends|meeting_budgets meeting_budgets)_verdict ' "$here/scripts/rig-live.sh")" -eq 2 ] \
    && [ "$(grep -c -- '--lock || true' "$wf")" -eq 1 ] && [ "$(grep -c -- '--meeting-budgets ||' "$wf")" -eq 1 ]
}
expect 0 "#1630: the lock and the 20 minutes are on no list, and each is run once" alone_checks
# The script takes the arguments the workflow gives it, and no others.
live_takes() {
  bash -c "$(sed -n '/^case "\$# /,/^esac/p' "$here/scripts/rig-live.sh"); exit 0" rig-live "$@" 2> /dev/null
}
for n in --no-soak --sense-starts --lock --meeting-budgets; do expect 0 "#1630: rig-live.sh takes $n" live_takes a b c d "$n"; done
expect 0 "#1630: rig-live.sh takes four arguments" live_takes a b c d
expect 1 "#1630: rig-live.sh refuses another flag" live_takes a b c d --look
expect 1 "#1630: rig-live.sh refuses three arguments" live_takes a b c
expect 1 "#1630: rig-live.sh refuses six arguments" live_takes a b c d --lock x
expect 0 "#1630: rig-live.sh takes the names of the checks to run" live_takes a b c d --only "one two"
expect 1 "#1630: rig-live.sh refuses --only without names" live_takes a b c d --only
# A run of named checks: only the starts they stand on, only their lines, and nothing green that did not run.
ask_only() ( live_ask_only "$here/rig/live-checks.txt" "$scratch/only.txt" "$1" )
expect 0 "#1630: checks are run by their names" ask_only "bubble_countdown each_side_in_its_own_file"
expect 1 "#1630: a name that is on no list is refused" ask_only "bubble_countdown not_a_check"
expect 1 "#1630: a check that stands on no start of its own is refused" ask_only "soak"
expect 0 "spec 922: the agent's checks are run by their names" ask_only "$(live_names "$here/rig/live-checks.txt" | grep '^agent_' | tr '\n' ' ')"
expect 0 "a picture is asked for by name beside a check" ask_only "bubble_countdown agent_card_picture"
expect 1 "a picture with no check beside it is refused" ask_only "agent_card_picture"
expect 1 "a picture twice is refused" ask_only "bubble_countdown agent_card_picture agent_card_picture"
# A picture stands on no list, so no report waits for it.
picture_asked() ( # <names> : taken, with its start, and not among the checks
  live_ask_only "$here/rig/live-checks.txt" "$scratch/only.txt" "$1" > /dev/null \
    && picture_wanted agent_card_picture && start_wanted run2l-picture && ! grep -q picture "$scratch/only.txt"
)
expect 0 "a picture asked for is taken" picture_asked "bubble_countdown agent_card_picture"
expect 1 "a run of other checks takes no picture" picture_asked "bubble_countdown"
expect 1 "a whole night takes no picture" picture_wanted agent_card_picture
picture_in_part() ( live_ask_part "$here/rig/live-checks.txt" desk "$scratch/part.txt" "$scratch/part-awaiting.txt" > /dev/null; picture_wanted agent_card_picture )
expect 1 "a part of the night takes no picture" picture_in_part
# shellcheck disable=SC2016 # the script's own words
expect 0 "the picture's start asks first" grep -qxF 'if [ "$agent_up" = 1 ] && picture_wanted agent_card_picture; then' "$root/scripts/rig-live.sh"
expect 1 "#1630: a name twice is refused" ask_only "bubble_countdown bubble_countdown"
expect 1 "#1630: no name at all is refused" ask_only " "
only_starts() ( # <names> <start>
  live_ask_only "$here/rig/live-checks.txt" "$scratch/only.txt" "$1" > /dev/null && start_wanted "$2"
)
expect 0 "#1630: the start of a named check is made" only_starts "black_pill_held bubble_countdown" black-pill-reduced
expect 0 "spec 922: the start that gives the agent its model is made for its checks" only_starts "agent_words_pasted" run2l
expect 0 "spec 922: the start with a key typed in Home is made for its check" only_starts "agent_card_after_typing" run2l-home
# A start of the agent's run that no name asks for would be skipped in a run by name, and its half not seen.
agent_starts_named() { # <rig-live.sh>
  local s t starts=" "
  for t in $(live_names "$here/rig/live-checks.txt" | grep '^agent_') agent_card_picture; do starts="$starts$(live_starts_of "$t") "; done
  # shellcheck disable=SC2013 # a start's name is one word
  for s in $(grep -oE 'start_app run2l[a-z0-9-]*' "$1" | sed 's/start_app //'); do
    [[ "$starts" == *" $s "* ]] || { echo "no name asks for the start '$s'"; return 1; }
  done
}
expect 0 "spec 922: every start of the agent's run is made for a name" agent_starts_named "$here/scripts/rig-live.sh"
echo "start_app run2l-other scenario" > "$scratch/other-start.sh"
expect 1 "spec 922: a start of the agent's run that no name asks for is caught" agent_starts_named "$scratch/other-start.sh"
expect 0 "#1630: run 1 is always made" only_starts "bubble_countdown" run1
expect 1 "#1630: another start is not" only_starts "bubble_countdown" ask-box
expect 1 "#1630: nor one whose name begins alike" only_starts "bubble_countdown" count
expect 0 "#1630: without names every start is made" start_wanted ask-box
only_reports() ( # <report> : the lines and exit of a run that was asked for one of two checks
  tap="$scratch/only.tap" failures=0 missed_clicks="$scratch/only-missed"
  : > "$missed_clicks"
  echo "# live" > "$tap"
  live_ask_only "$here/rig/live-checks.txt" "$scratch/only.txt" bubble_countdown > /dev/null
  echo "a click of another run" > "$missed_clicks"
  report_check native_look false
  report_left_out soak
  forget_told_clicks
  [ -z "$1" ] || report_check bubble_countdown "$1"
  live_close "$scratch/only.txt" true
) > /dev/null
only_said() { only_reports "$1"; [ "$(tail -1 "$scratch/only.tap")" = "# exit $2" ] && ! grep -qE "native_look|soak" "$scratch/only.tap"; }
expect 0 "#1630: a named check that passes is green, and the others say nothing" only_said true 0
expect 0 "#1630: a named check that fails is red" only_said false 1
expect 0 "#1630: a named check that never reported is red" only_said "" 1
# Every start that live_starts_of names is one that the scripts make, and start_app asks before it makes one.
# shellcheck disable=SC2016 # the script's own words
only_wired() {
  local t s
  for t in $(live_names "$here/rig/live-checks.txt"); do
    for s in $(live_starts_of "$t"); do
      grep -qE "start_app $s( |\$)" "$here/scripts/rig-live.sh" "$here/scripts/rig-live-meetings.sh" || { echo "no start '$s'"; return 1; }
    done
  done
  sed -n '/^start_app() {$/,/^}$/p' "$here/scripts/rig-live.sh" | sed -n 2p | grep -qxF '  if ! start_wanted "$1"; then'
}
expect 0 "#1630: the starts of the named checks are the scripts' own" only_wired
# Named by hand only, and a night never leaves a check out by it.
# shellcheck disable=SC2016 # written as is
only_by_name() { # <live.yml>
  [ "$(grep -c -- '--only "\$ONLY" ||' "$1")" -eq 1 ] \
    && grep -qF "if: github.event_name == 'workflow_dispatch' && inputs.only != ''" "$1" \
    && [ "$(grep -c '&& !inputs.only' "$1")" -eq 1 ] && grep -qF '|| inputs.only) && ' "$1" && [ "$(grep -F '${{ inputs.only' "$1")" = '          ONLY: ${{ inputs.only }}' ]
}
expect 0 "#1630: the workflow runs named checks by hand only, apart from the night" only_by_name "$wf"
# R-7: when the sign could not be seen, by the times of HyperMe's own log.
unseen_said() ( # <time of the warning, or none> <starts> <what is said>
  tap="$scratch/unseen.tap"
  : > "$tap"
  : > "$scratch/unseen.log"
  [ "$1" = none ] || printf '%s\tWARN\thyperme::meetings\tmeetings: the red sign is not on the screen; red icon: true\n' "$1" > "$scratch/unseen.log"
  # shellcheck disable=SC2086 # one line a start
  printf '%s\n' $2 > "$scratch/unseen.starts"
  say_unseen x "$scratch/unseen.log" "$scratch/unseen.starts" > /dev/null
  grep -qF "$3" "$tap"
)
expect 0 "1293 R-7: a sign not seen yet is told apart from one lost" unseen_said 1000 "1062 90000" "62 ms before the recording began"
expect 0 "1293 R-7: a sign lost during a recording is named" unseen_said 5000 "1062 90000" "LOOK: the red sign could not be seen 3938 ms after"
expect 0 "1293 R-7: one with no recording known is named" unseen_said 5000 "" "LOOK: the red sign could not be seen, and no"
expect 0 "1293 R-7: a log without the line says so" unseen_said none "1062" "never said"
expect 1 "1293 R-7: with no recording nothing is said" unseen_said none "" "never said"
yes_without_store() (
  live_dir="$scratch/yes"
  mkdir -p "$live_dir"
  # shellcheck disable=SC2329 # called by live_yes
  meet() { :; }
  # shellcheck disable=SC2329 # called by live_yes
  meet_answer() { :; }
  # shellcheck disable=SC2329 # called by live_yes
  live_now() { echo 1; }
  # shellcheck disable=SC2329 # called by live_yes
  until_n() { :; }
  # shellcheck disable=SC2329 # called by live_yes
  task_db() { return 1; }
  live_yes
)
expect 0 "#1630: a store that cannot be read does not undo a yes" yes_without_store
# What the two runs of one check use of rig-live.sh is defined before they leave it.
alone_defined() {
  local branch name line kind used late=""
  # shellcheck disable=SC2016 # the script's own text
  branch=$(grep -n '^if \[ -n "\$meeting_only" \]' "$here/scripts/rig-live.sh" | cut -d: -f1)
  is_count "$branch" || return 1
  while IFS=: read -r line name kind; do
    # A function by its word outside comments, a variable by its $.
    if [ "$kind" = "=" ]; then used="\\\$\\{?$name([^A-Za-z0-9_]|\$)"; else used="(^|[^A-Za-z0-9_\$])$name([^A-Za-z0-9_=]|\$)"; fi
    if [ "$line" -gt "$branch" ] && sed 's/^ *#.*//; s/ # .*//' "$here/scripts/rig-live-meetings.sh" | grep -qE -- "$used" \
      && ! head -n "$branch" "$here/scripts/rig-live.sh" | grep -qE "^ *$name(=|\(\))" \
      && ! grep -qE "^ *$name(=|\(\))|^ *local .*$name" "$here/scripts/rig-live-meetings.sh"; then late="$late $name"; fi
  done < <(grep -nE '^[A-Za-z_][A-Za-z0-9_]*(=|\(\))' "$here/scripts/rig-live.sh" | sed -E 's/^([0-9]+):([A-Za-z0-9_]+)(=|\().*/\1:\2:\3/')
  [ -z "$late" ] || { echo "defined too late:$late"; return 1; }
}
expect 0 "#1630: what the lock and the 20 minutes use is there when they run" alone_defined
# The permissions of the bundle (#1630). The costly mistake: writing them on a person's Mac. Nothing real can run:
# `sudo` here only notes what it was asked, the path is made up, and PATH has no program at all.
allow_as() ( # <user> <model> <databases> [VAR=value…]
  local user=$1 model=$2 databases=$3
  shift 3
  unset GITHUB_ACTIONS RUNNER_ENVIRONMENT ImageOS
  # shellcheck disable=SC2163 # each is VAR=value
  [ $# -eq 0 ] || export "$@"
  : > "$scratch/sudo-asked"
  # shellcheck disable=SC2123 # on purpose
  # shellcheck disable=SC2030,SC2031 # each test sets its own, in a shell of its own
  PATH=/nonexistent
  id() { echo "$user"; }
  sysctl() { echo "$model"; }
  sudo() { echo "$*" >> "$scratch/sudo-asked"; }
  live_signed() { signed_as "$1"; }
  # shellcheck disable=SC2086 # one argument per database
  live_allow "${allow_app:-$scratch/signed/HyperMe Rig.app}" $databases
)
# The two bundles, with no program in them; signed_as says what codesign would.
mkdir -p "$scratch/signed/HyperMe Rig.app" "$scratch/signed/HyperMe Rig Ear.app"
signed_as() {
  case "$1" in
    *"/HyperMe Rig.app") echo "org.hyperme.rig.meetings aaa" ;;
    *"/HyperMe Rig Ear.app") echo "${ear_signed-org.hyperme.rig.ear bbb}"; [ -n "${ear_signed-x}" ] ;;
    *) return 1 ;;
  esac
}
hosted_env="GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS=macos26"
refuses_to_allow() { # as allow_as: refused, said so, nothing asked of sudo and nothing at the path
  local said status=0
  said=$(allow_as "$1" "$2" "$scratch/made-up/TCC.db" "${@:3}") || status=$?
  [ "$status" = 2 ] && [[ "$said" == REFUSED:* ]] && [ ! -s "$scratch/sudo-asked" ] && [ ! -e "$scratch/made-up" ]
}
# shellcheck disable=SC2086 # one argument per variable
{
  expect 0 "#1630: no permission is written with no variables" refuses_to_allow runner VirtualMac2,1
  expect 0 "#1630: nor for another user" refuses_to_allow owner VirtualMac2,1 $hosted_env
  expect 0 "#1630: nor on a real Mac that has the variables and the user" refuses_to_allow runner Mac16,1 $hosted_env
  expect 0 "#1630: nor when the machine does not say what it is" refuses_to_allow runner "" $hosted_env
  expect 0 "#1630: nor on a self-hosted runner" refuses_to_allow runner VirtualMac2,1 GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=self-hosted ImageOS=macos26
  expect 0 "#1630: nor on another image" refuses_to_allow runner VirtualMac2,1 GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS=ubuntu24
}
# On a hosted Mac: these five, for this identifier alone, in each database.
allows_five() {
  local service db
  # shellcheck disable=SC2086
  allow_as runner VirtualMac2,1 "$scratch/made-up/a.db $scratch/made-up/b.db" $hosted_env || return 1
  [ "$(grep -c . "$scratch/sudo-asked")" = 10 ] && [ "$(grep -cF "', 'org.hyperme.rig.meetings', 0, 2, " "$scratch/sudo-asked")" = 10 ] || return 1
  for db in a b; do
    for service in Microphone AudioCapture Accessibility PostEvent ListenEvent; do
      [ "$(grep -F "made-up/$db.db" "$scratch/sudo-asked" | grep -cF "values ('kTCCService$service', ")" = 1 ] || return 1
    done
  done
  [ ! -e "$scratch/made-up" ]
}
expect 0 "#1630: a hosted Mac gets the five, for the bundle's identifier alone" allows_five
# The program that listens first: two, under its own identifier.
allows_two() {
  local service allow_app="$scratch/signed/HyperMe Rig Ear.app"
  # shellcheck disable=SC2086
  allow_as runner VirtualMac2,1 "$scratch/made-up/a.db" $hosted_env || return 1
  [ "$(grep -c . "$scratch/sudo-asked")" = 2 ] || return 1
  for service in Microphone AudioCapture; do
    grep -qF "values ('kTCCService$service', 'org.hyperme.rig.ear', 0, 2, " "$scratch/sudo-asked" || return 1
  done
}
expect 0 "#1630: the program that listens gets two, under its own identifier" allows_two
# What macOS asked about in run 52289144631: one identifier with two signatures. Neither program gets any.
refuses_signed() { # <what codesign says of the program that listens> <the words>
  local ear_signed=$1 allow_app said status
  for allow_app in "$scratch/signed/HyperMe Rig.app" "$scratch/signed/HyperMe Rig Ear.app"; do
    status=0
    # shellcheck disable=SC2086
    said=$(allow_as runner VirtualMac2,1 "$scratch/made-up/a.db" $hosted_env) || status=$?
    [ "$status" = 2 ] && [[ "$said" == REFUSED:*"$2"* ]] && [ ! -s "$scratch/sudo-asked" ] || { echo "$status: $said"; return 1; }
  done
}
expect 0 "#1630: two signatures under one identifier get no permission" refuses_signed "org.hyperme.rig.meetings bbb" "different signatures"
expect 0 "#1630: nor does a program whose signature cannot be read" refuses_signed "" "no signature could be read"
same_twice() { local ear_signed="org.hyperme.rig.meetings aaa"; live_signed() { signed_as "$1"; }; live_apart "$scratch/signed"; }
expect 0 "#1630: one program in two bundles is one signature" same_twice
no_other_program() {
  local ear_signed="org.example.other bbb" allow_app="$scratch/signed/HyperMe Rig Ear.app" said
  # shellcheck disable=SC2086
  said=$(allow_as runner VirtualMac2,1 "$scratch/made-up/a.db" $hosted_env) && return 1
  [[ "$said" == *"'org.example.other' gets no permission"* ]] && [ ! -s "$scratch/sudo-asked" ]
}
expect 0 "#1630: no other program gets any" no_other_program
# What codesign prints, read.
reads_signature() (
  codesign() { printf 'Executable=/x\nIdentifier=org.hyperme.rig.ear\nCandidateCDHashFull sha256=zz\nCDHash=abc\nSignature=adhoc\n'; }
  [ "$(live_signed /x)" = "org.hyperme.rig.ear abc" ] || return 1
  codesign() { echo "/x: code object is not signed at all"; }
  ! live_signed /x
)
expect 0 "#1630: a signature is its identifier and its hash" reads_signature
# Asked before each write, not once: a guard that says no from the fourth on (the first is asked before any) leaves two.
allow_asks_each_time() (
  asked=0
  : > "$scratch/sudo-asked"
  live_hosted() { asked=$((asked + 1)); [ "$asked" -le 3 ]; }
  sudo() { echo "$*" >> "$scratch/sudo-asked"; }
  live_signed() { signed_as "$1"; }
  ! live_allow "$scratch/signed/HyperMe Rig.app" "$scratch/made-up/TCC.db" && [ "$(grep -c . "$scratch/sudo-asked")" = 2 ]
)
expect 0 "#1630: the guard is asked before each write" allow_asks_each_time
# live_allowed: one that is missing, refused or cannot be read is a missing permission.
allowed_with() ( # <what the record of system sound says>
  answer=$1
  live_hosted() { return 0; }
  sudo() { case "$*" in *kTCCServiceAudioCapture*) echo "$answer" ;; *) echo 2 ;; esac; }
  live_allowed "${2:-org.hyperme.rig.meetings}" "$scratch/made-up/TCC.db"
)
expect 0 "#1630: the five are there" allowed_with 2
expect 0 "#1630: the two are there" allowed_with 2 org.hyperme.rig.ear
expect 1 "#1630: another program's are not looked for" allowed_with 2 org.example.other
expect 1 "#1630: one that is not there is missing" allowed_with ""
expect 1 "#1630: one refused is missing" allowed_with 0
expect 1 "#1630: records that cannot be read are missing" allowed_with "Error: unable to open database file"
# What the bundle heard before the app starts.
ear_log() { # <times the call's tone> <its dB> <times the user's> <its dB>
  local n
  for n in $(seq 1 "$1"); do echo "{\"ev\":\"tones\",\"side\":\"system\",\"db\":{\"440\":$2,\"880\":-160}}"; done
  for n in $(seq 1 "$3"); do echo "{\"ev\":\"tones\",\"side\":\"mic\",\"db\":{\"440\":-160,\"880\":$4}}"; done
  echo '{"ev":"end"}'
}
heard_with() { ear_log "$@" > "$scratch/ear.jsonl"; live_heard "$scratch/ear.jsonl"; }
expect 0 "#1630: both sides heard" heard_with 5 -32 5 -38
expect 1 "#1630: the probe's answer, no system sound at all, is not heard" heard_with 0 0 26 -32
expect 1 "#1630: a refusal's zeros are not heard" heard_with 5 -160 5 -38
expect 1 "#1630: two seconds are too few" heard_with 2 -32 5 -38
expect 1 "#1630: a microphone that hears nothing" heard_with 5 -32 5 -90
expect 1 "#1630: no log of what it heard" live_heard "$scratch/no-such-ear.jsonl"
# What macOS shows.
asking_is() { [ "$(live_asking "$1" "$2")" = "$3" ]; }
expect 0 "#1630: nothing on the screen" asking_is 0 0 none
expect 1 "#1630: a question is told" asking_is 1 0 none
expect 1 "#1630: a warning is told" asking_is 0 1 none
expect 1 "#1630: an error of System Events is not none" asking_is "execution error: not allowed (-1743)" 0 none
expect 1 "#1630: no answer of System Events is not none" asking_is "" 0 none
expect 1 "#1630: no window list is not none" asking_is 0 "" none
warnings_are() { [ "$(printf '%b' "$1" | live_warnings)" = "$2" ]; }
expect 0 "#1630: a window of macOS's question counts" warnings_are '9\t4\tUserNotificationCenter\t8\t1\t380\t118\t260\t208\t\n8\t5\tFinder\t0\t1\t0\t0\t9\t9\t\n' 1
expect 0 "#1630: so does its Accessibility window (#855)" warnings_are '9\t4\tuniversalAccessAuthWarn\t8\t1\t380\t118\t260\t208\tKeystroke Receiving\n' 1
expect 0 "#1630: one that is off the screen does not" warnings_are '9\t4\tUserNotificationCenter\t8\t0\t380\t118\t260\t208\t\n' 0
expect 0 "#1364: one that came or went as the list was read does" warnings_are '9\t4\tUserNotificationCenter\t8\t?\t380\t118\t260\t208\t\n' 1
expect 0 "#1630: no window list gives no number" warnings_are '' ''
# live_launch: what `open` is told, with nothing started.
# shellcheck disable=SC2329 # called by live_launch
opened_with() (
  work="$scratch" port=4444 binary=/x/target/debug/hyperme live_app="$scratch/made-up/HyperMe Rig.app"
  # shellcheck disable=SC2030,SC2031 # each test sets its own, in a shell of its own
  export GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS=macos26
  live_gone() { return 0; }
  start_find_pid() { [ "$1" = "$live_app/Contents/MacOS/hyperme" ] && echo 77; }
  open() { printf '%s\n' "$@" > "$scratch/opened"; }
  live_launch real-streams && [ "$pid" = 77 ] && [ "$(tail -1 "$scratch/opened")" = "$live_app" ] || return 1
  for n in HYPERME_REQUIRE_TEST_COPY=1 "HYPERME_RIG=$scratch/real-streams.toml" TAURI_WEBDRIVER_PORT=4444 GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS=macos26; do
    grep -A1 -xF -- --env "$scratch/opened" | grep -qxF -- "$n" || return 1
  done
)
expect 0 "#1630: the bundle gets the scenario, the port and GitHub's variables" opened_with
# shellcheck disable=SC2329 # called by live_launch
not_opened() (
  RIG_E2E_TICK=0 tick=0 work="$scratch" binary=/x/hyperme live_app="$scratch/made-up/HyperMe Rig.app"
  rm -f "$scratch/opened"
  live_gone() { return 1; }
  open() { : > "$scratch/opened"; }
  ! live_launch again && [ ! -e "$scratch/opened" ] && [ "$(live_not_started)" = "the app before it had not ended after 10 s" ]
)
expect 0 "#1630: no second start while the first has not ended" not_opened
# Why it did not start is what failed, and the driver only when the app was there.
# shellcheck disable=SC2329 # called by live_launch
says_why() ( # <status of open> <the pid found> <the words>
  tick=0 work="$scratch" port=1 binary=/x/hyperme live_app="$scratch/made-up/HyperMe Rig.app" status=$1 found=$2
  # shellcheck disable=SC2030,SC2031 # each test sets its own, in a shell of its own
  export GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS=macos26
  live_why="of an earlier start"
  live_gone() { return 0; }
  open() { return "$status"; }
  start_find_pid() { echo "$found"; }
  live_launch x
  live_not_started | grep -qF "$3"
)
expect 0 "#1630: a bundle that macOS did not open is told" says_why 1 "" "macOS did not open the bundle"
expect 0 "#1630: an app that never came up is told" says_why 0 "" "no process of the bundle"
expect 0 "#1630: with the app there, it is the driver" says_why 0 77 "the driver of the rig build did not answer"
# One that came up too late is ended by its full path, and no other program is. The processes are made up.
# shellcheck disable=SC2329 # called by live_end_app
late_app_ends() ( # <what the app does when asked to end: ends or stays>
  tick=0 binary=/x/hyperme live_app="$scratch/made-up/HyperMe Rig.app" how=$1
  printf '%s\n' "  71 $live_app/Contents/MacOS/hyperme" "  72 /Applications/HyperMe.app/Contents/MacOS/hyperme" "  73 $scratch/made-up/other/hyperme" > "$scratch/processes"
  : > "$scratch/killed"
  ps() { cat "$scratch/processes"; }
  # shellcheck disable=SC2032 # never through sudo
  kill() {
    echo "$*" >> "$scratch/killed"
    if [ "$how" = ends ] || [ "$1" = -9 ]; then sed -i.b '/^  71 /d' "$scratch/processes"; fi
  }
  live_end_app
  if [ "$how" = ends ]; then want="71"; else want="71 -9 71"; fi
  [ "$(tr '\n' ' ' < "$scratch/killed")" = "$want " ] && [ "$(grep -c . "$scratch/processes")" = 2 ] || return 1
  : > "$scratch/killed"
  live_app=""
  live_end_app && [ ! -s "$scratch/killed" ]
)
expect 0 "#1630: an app that came up late is ended, and no other" late_app_ends ends
expect 0 "#1630: one that does not end when asked is killed, and no other" late_app_ends stays
# The files are read into one shell: a name defined twice would quietly be another function.
names_once() {
  local twice
  twice=$(sed -nE 's/^([a-z_]+)\(\).*/\1/p' "$here"/scripts/rig-{e2e-lib,live-lib,live,live-meetings,live-bundle}.sh "$here/rig/probe/start-lib.sh" | sort | uniq -d | grep -E '^(live|start)_')
  [ -z "$twice" ] || { echo "defined twice: $twice"; return 1; }
}
expect 0 "#1630: no function of the meetings' runs is defined twice" names_once
# The bundle is for the meetings alone, and the writing for the one place behind the guard.
bundle_alone() {
  [ "$(grep -c 'live_app' "$here/scripts/rig-live.sh")" = 1 ] \
    && [ "$(grep -rlE 'live_(allow|ready) ' "$here/scripts" "$here/rig" "$here/.github" | grep -v test-rig-live.sh | sed 's|.*/||' | sort | tr '\n' ' ')" = "rig-live-bundle.sh rig-live-meetings.sh " ] \
    && [ "$(grep -c '^ *live_begin ' "$here/scripts/rig-live-meetings.sh")" = 4 ] && ! grep -q 'live_begin' "$here/scripts/rig-live.sh"
}
expect 0 "#1630: only the four runs of meetings use the bundle" bundle_alone
# No sound among the evidence: neither the data folder nor a .wav of any run. The one exception, by its whole
# line, is the busy Mac's comparison (#1293): run by hand, with no meeting, and its files hold only the test's tone.
# shellcheck disable=SC2016 # the workflow's own line
no_sound_kept() { ! sed -n "/Keep the run's evidence/,/retention-days/p" "$wf" | grep -E '^ *\$' | grep -vxF '            ${{ runner.temp }}/live/busy-*.wav' | grep -E 'wav|/data|/real-(streams|lock|budgets)(/\*)?$'; }
expect 0 "#1630: no sound goes out with the evidence" no_sound_kept
# The invented sound of two meetings goes out on its own, for three days: their folders and no other, and in them
# the two files of the meeting with tones and what the other program heard beside it, and the two files of the one
# whose sound was held (live::lost_sound_comes_back).
# shellcheck disable=SC2016 # the workflow's own lines and the script's
invented_sound_only() {
  local step
  step=$(sed -n "/Keep the invented sound/,/if-no-files-found/p" "$wf")
  [ "$(grep '^ *\$' <<< "$step" | tr -d ' ' | sort | tr '\n' ' ')" = '${{runner.temp}}/live-retry/real-freeze/kept/*.wav ${{runner.temp}}/live-retry/real-streams/kept/*.wav ${{runner.temp}}/live/real-freeze/kept/*.wav ${{runner.temp}}/live/real-streams/kept/*.wav ' ] \
    && grep -qx ' *retention-days: 3' <<< "$step" \
    && [ "$(grep -c '/kept' "$here/scripts/rig-live-meetings.sh")" = 5 ] \
    && [ "$(cat "$here"/scripts/rig-live*.sh | grep -c 'live_dir/kept/')" = 3 ] \
    && sed -n '/^meeting_gets_its_sound_back() {/,/^}/p' "$here/scripts/rig-live-meetings.sh" \
      | grep -qF 'cp "$(meet_folder "$id")/me.wav" "$(meet_folder "$id")/them.wav" "$live_dir/kept/"'
}
expect 0 "#1630: the sound that goes out is of the two meetings with tones, for three days" invented_sound_only
# A stand-in's voice is a program's sound: its opposite takes it out of the Mac's, and the microphone keeps it.
# best_of <what the program that listens hears at each try: the microphone's dB, the Mac's>
best_of() {
  local tries=0 live_mirror=x live_dir="$scratch/best" all=("$@") status
  rm -rf "$scratch/best"
  mkdir -p "$live_dir"
  echo "ready ${asks-none}" > "$live_dir/looks.txt"
  live_listen() {
    local i me system
    read -r me system <<< "${all[$tries]}"
    tries=$((tries + 1))
    # As the voice itself says it, when it plays with its opposite.
    [ -z "$live_mirror" ] || [ -z "${mic-no}" ] || echo "{\"ev\":\"voice_input\",\"mic\":\"${mic-no}\",\"t\":1}" >> "$live_dir/voice.jsonl"
    for i in 1 2 3 4 5 6; do
      echo "{\"ev\":\"tones\",\"side\":\"mic\",\"db\":{\"440\":-160,\"880\":$me}}"
      echo "{\"ev\":\"tones\",\"side\":\"system\",\"db\":{\"440\":-14,\"880\":$([ "$i" = 1 ] && echo -30 || echo "$system")}}"
    done > "$live_dir/ear.jsonl"
    live_heard "$live_dir/ear.jsonl" > /dev/null
  }
  live_listen_best > "$live_dir/said"
  status=$?
  echo "$status $tries '$live_mirror' $(grep -c 'THE VOICE IS IN' "$live_dir/said")"
}
best_is() { local want=$1 got; shift; got=$(best_of "$@"); [ "$got" = "$want" ] || { echo "$got"; return 1; }; }
expect 0 "#1630: an opposite that takes the voice out is kept" best_is "0 1 '0.125' 0" "-38 -78"
expect 0 "#1630: when it leaves the voice in, that is said and the voice plays alone" best_is "0 2 '' 1" "-38 -21" "-38 -38"
expect 0 "#1630: just over the limit is still in" best_is "0 2 '' 1" "-38 -55" "-38 -38"
expect 0 "#1630: also after one that the microphone does not hear" best_is "0 2 '' 1" "-160 -160" "-38 -38"
expect 0 "#1630: a voice never heard is no run" best_is "1 2 '' 0" "-160 -160" "-160 -160"
best_with_microphone() { local mic=$1; best_is "0 2 '' 1" "-38 -78" "-38 -38"; }
expect 0 "#1630: a voice that is a program with the microphone open is not used with a call" best_with_microphone yes
expect 0 "#1630: nor one of which macOS does not say" best_with_microphone "not known"
expect 0 "#1630: nor one that never said it" best_with_microphone ""
asked_once() { local asks="macOS asks for a permission: 1 questions, 0 warnings"; best_is "1 1 '0.125' 0" "-160 -160" "-38 -90"; }
expect 0 "#1630: with a question of macOS on the screen nothing is started again" asked_once
asked_and_heard() { local asks="macOS asks for a permission: 1 questions, 0 warnings"; best_is "1 1 '0.125' 0" "-38 $1" "-38 -90"; }
expect 0 "#1630: nor when both sides were heard" asked_and_heard -21
expect 0 "#1630: nor is a run begun with it, however good the sound" asked_and_heard -90
speaks_with() { # <live_mirror>: how the voice is played
  local live_mirror=$1 live_voice="" live_dir="$scratch/speaks"
  mkdir -p "$live_dir"
  printf '#!/bin/bash\nprintf "%%s|" "$@"\n' > "$live_dir/meet" && chmod +x "$live_dir/meet"
  : > "$live_dir/voice.jsonl"
  live_speak 880; wait "$live_voice"
  cat "$live_dir/voice.jsonl"
}
speaks_is() { local got; got=$(speaks_with "$1"); [ "$got" = "$2" ] || { echo "$got"; return 1; }; }
expect 0 "#1630: the voice with its opposite" speaks_is 0.125 "voice|--by|0.125|--tone|880|--secs|2400|"
expect 0 "#1630: the voice alone" speaks_is "" "call|--device|BlackHole 16ch|--channel|3|--tone|880|--secs|2400|"
beside_no_microphone() { local said; said=$(live_dir="$scratch/beside-ear" pid=77 work=/w GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=github-hosted ImageOS=macos26; open() { echo "$*"; }; live_beside 45); [[ "$said" == *"/w/bundle/HyperMe Rig Ear.app --args record --secs 45 --tap --skip 77 "* && "$said" != *--mic* ]]; }
expect 0 "#1630: beside HyperMe it opens no microphone and leaves HyperMe's sounds out" beside_no_microphone
# The two tools: a stream by another program, one that began before the stretch, and a tone in a file.
streams_tool() (
  d="$scratch/streams-tool"
  mkdir -p "$d"
  printf '%s\n' '{"ev":"begin","t":1.0}' '{"ev":"poll","pid":9,"app":"call","mic":true,"t":2}' \
    '{"ev":"poll","pid":7,"app":"hyperme","mic":true,"t":5}' '{"ev":"gone","pid":7,"app":"hyperme","t":9}' > "$d/w"
  t() { python3 -I "$root/rig/live/streams.py" "$d/w" "$@"; }
  t 7 2 4 | jq -e '.open == 0 and .others == ["call"]' > /dev/null && t 7 6 20 | jq -e '.open == 3' > /dev/null \
    && t 7 9 20 | jq -e '.open == 0' > /dev/null && ! t 7 0 4 2> /dev/null
)
expect 0 "#1630: the witness's lines give the seconds with a stream open" streams_tool
tones_tool() (
  d="$scratch/tones-tool"
  mkdir -p "$d"
  python3 -I - "$d/a.wav" << 'PY'
import array, math, sys, wave
def at(t):
    hz = 440 if t < 3 else 880 if t < 5 else 0
    return .1 * math.sin(2 * math.pi * hz * t) + (.1 * math.sin(2 * math.pi * 1000 * t) if t >= 6 else 0)
with wave.open(sys.argv[1], "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
    w.writeframes(array.array("h", (int(32767 * at(i / 16000)) for i in range(16000 * 7))).tobytes())
PY
  [ "$(python3 -I "$root/rig/live/tones.py" "$d/a.wav" 440 880 | jq -c '[.with["440"],.with["880"],.other]')" = '["1110000","0001100","0000001"]' ] \
    && : > "$d/bad.wav" && ! python3 -I "$root/rig/live/tones.py" "$d/bad.wav" 440 2> /dev/null
)
expect 0 "#1630: a file's tones, by the second, and what is none of them" tones_tool
# lost_tool <want> <HyperMe's sound> <the other's>: what lost.py says of two recordings of 10 s, of which the
# other's began half a second later. Each is given as the stretches of the call that it has, in the call's seconds.
lost_tool() {
  local d="$scratch/lost-tool"
  mkdir -p "$d"
  python3 -I - "$d" "$2" "$3" << 'PY'
import array, math, sys, wave
def write(name, rate, begins, has):
    has = [tuple(map(float, x.split("-"))) for x in has.split()]
    def at(t):
        return 3000 * math.cos(2 * math.pi * 440 * t) if any(a <= t < b for a, b in has) else 0
    with wave.open(f"{sys.argv[1]}/{name}.wav", "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate)
        w.writeframes(array.array("h", (int(at(begins + i / rate)) for i in range(int(rate * (10 if begins == 0 else 11))))).tobytes())
write("them", 16000, 0, sys.argv[2])
write("heard", 48000, .5, sys.argv[3])
PY
  # The meeting began at 1000 s of the wall clock, which is 900 s ahead of the other.
  [ "$(python3 -I "$root/rig/live/lost.py" both "$d/them.wav" 1000000 "$d/heard.wav" 100.5 900 | jq -c .both)" = "$1" ]
}
expect 0 "#1630: both lost it at once" lost_tool true "0.1-5" "0.1-5"
expect 0 "#1630: a moment of sound after the break is not its return" lost_tool true "0.1-4.8 4.97-4.98" "0.1-4.8"
expect 0 "#1630: HyperMe alone lost it" lost_tool false "0.1-5" "0.1-20"
expect 0 "#1630: the other alone lost it" lost_tool false "0.1-20" "0.1-5"
expect 0 "#1630: the other lost it a second later" lost_tool false "0.1-5" "0.1-6"
expect 0 "#1630: the other had it again" lost_tool false "0.1-5" "0.1-5 7-20"
expect 0 "#1630: HyperMe had it again" lost_tool false "0.1-5 7-20" "0.1-5"
expect 0 "#1630: a call that hangs up at the end is no loss" lost_tool false "0.1-8.5" "0.1-8.5"
expect 0 "#1630: two files that never had any sound" lost_tool false "" ""
# call_tool: what lost.py says of the call's file with the other program's log and HyperMe's, on made-up sound.
# Everything is in seconds of the meeting, which began at 100 of the other's clock, and at 7100 of HyperMe's: that
# one went on while the Mac slept. `them` and `ear` are the
# stretches with the tone; `breaks` `<at>:<ms>` are in the other's log, and what its file leaves out; `swaps`
# `<at>:<ms>:<opened>` in HyperMe's. EAR_HZ is the other's tone. `me` is the microphone's, for `frozen`. <change>: shell run on the files.
made_up_call() { # <folder> <them> <ear> <breaks> <swaps> [me]
  mkdir -p "$1"
  python3 -I - "$@" << 'PY'
import array, json, math, os, sys, wave
d, them, ear, breaks, swaps = sys.argv[1:6]
def spans(text): return [tuple(map(float, x.split("-"))) for x in text.split()]
def write(name, rate, times, has, hz):
    has = spans(has)
    with wave.open(f"{d}/{name}.wav", "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate)
        w.writeframes(array.array("h", (int(3000 * math.cos(2 * math.pi * hz * t)) if any(a <= t < b for a, b in has) else 0 for t in times)).tobytes())
write("them", 16000, [i / 16000 for i in range(16000 * 16)], them, 440)
write("me", 16000, [i / 16000 for i in range(16000 * 16)], sys.argv[6] if len(sys.argv) > 6 else "0.1-16", 880)
# The other began half a second later, and its file has no time for a break.
rate, breaks = 48000, [tuple(map(float, x.split(":"))) for x in breaks.split()]
times, said = [], [{"ev": "tap_first", "at": 100.5}]
for i in range(rate * 17):
    t = .5 + i / rate
    if all(not at <= t < at + ms / 1000 for at, ms in breaks): times.append(t)
for at, ms in breaks:
    said.append({"ev": "break", "at": 100 + at, "ms": ms, "frame": sum(t < at for t in times)})
said.append({"ev": "breaks", "count": len(breaks), "untimed": 0})
write("heard", rate, times, ear, int(os.environ.get("EAR_HZ", 440)))
open(f"{d}/heard.jsonl", "w").write("".join(json.dumps(x) + "\n" for x in said))
with open(f"{d}/app.log", "w") as f:
    f.write("1000500\tWARN\thyperme::meeting\tmeeting: something else\n")
    for x in swaps.split():
        at, ms, opened = map(float, x.split(":"))
        f.write(f"1000500\tWARN\thyperme_platform::meeting_capture\tmeeting: the others' recording went silent after a break of {int(ms)} ms at {(7100 + at) * 1000:.0f}, opening it again at {(7100 + opened) * 1000:.0f}, {(opened - at) * 1000:.0f} ms not heard so far\n")
PY
}
call_tool() { # <want: .both, how many repaired, whether something is wrong> <them> <ear> <breaks> <swaps> [change]
  local d="$scratch/call-tool" got
  made_up_call "$d" "$2" "$3" "$4" "$5" || return 1
  if [ -n "${6:-}" ]; then (cd "$d" && eval "$6") || return 1; fi
  # The meeting began at 1000 s of the wall clock.
  python3 -I "$root/rig/live/lost.py" call "$d/them.wav" "$d/me.wav" 1000000 "$d/heard.wav" "$d/heard.jsonl" "$d/app.log" 900 -6100 440 880 > "$d/said.json" || return 1
  got=$(jq -c '[.both, (.repaired | length), (.wrong | length > 0)]' "$d/said.json")
  [ "$got" = "$1" ] || { cat "$d/said.json"; return 1; }
}
env_call_tool() { local -x EAR_HZ=$1; shift; call_tool "$@"; } # <the other's Hz> <as call_tool>
expect 0 "#1630: a whole call has nothing wrong" call_tool "[false,0,false]" "0.1-16" "0.1-20" "" ""
expect 0 "#1630: a repaired death passes" call_tool "[false,1,false]" "0.1-6 6.8-16" "0.1-6" "6:270" "6:270:6.7"
expect 0 "#1630: with the other's recording brought back by the swap too" call_tool "[false,1,false]" "0.1-6 6.8-16" "0.1-6 6.9-20" "6:270" "6:270:6.7"
expect 0 "#1630: and with a crumb of sound in the hole" call_tool "[false,1,false]" "0.1-6 6.17-6.18 6.8-16" "0.1-6" "6:270" "6:270:6.7"
expect 0 "#1630: two repaired deaths are two" call_tool "[false,2,false]" "0.1-5 5.8-10 10.9-16" "0.1-5 6-10" "5:270 10:300" "5:270:5.7 10:300:10.8"
expect 0 "#1630: a break in the other's log moves what its file has after it" call_tool "[false,1,false]" "0.1-10 10.8-16" "0.1-10" "3:900 10:270" "10:270:10.7"
expect 0 "#1630: a swap while the other still heard the call is red" call_tool "[false,0,true]" "0.1-6 6.8-16" "0.1-20" "6:270" "6:270:6.7"
expect 0 "#1630: so is one with the other silent for 0.2 s only" call_tool "[false,0,true]" "0.1-6 6.8-16" "0.1-6 6.47-20" "6:270" "6:270:6.7"
expect 0 "#1630: and one with the other silent a second later" call_tool "[false,0,true]" "0.1-6 6.8-16" "0.1-7" "6:270" "6:270:6.7"
expect 0 "#1630: a swap that lost nothing is red" call_tool "[false,0,true]" "0.1-16" "0.1-20" "6:270" "6:270:6.7"
expect 0 "#1630: an other that never had the tone vouches for nothing" call_tool "[false,0,true]" "0.1-6 6.8-16" "" "6:270" "6:270:6.7"
expect 0 "#1630: nor does one that had another tone" env_call_tool 660 "[false,0,true]" "0.1-6 6.8-16" "0.1-6" "6:270" "6:270:6.7"
expect 0 "#1630: both lost it beside a break, with no swap: red" call_tool "[false,0,true]" "0.1-6" "0.1-6" "6:270" ""
expect 0 "#1630: also when it came back by itself" call_tool "[false,0,true]" "0.1-6 6.8-16" "0.1-6" "6:270" ""
expect 0 "#1630: both lost it for good with no break: the Mac's" call_tool "[true,0,false]" "0.1-6" "0.1-6" "" ""
expect 0 "#1630: a break of 4 ms is none" call_tool "[true,0,false]" "0.1-6" "0.1-6" "6:4" ""
expect 0 "#1630: nor is one two seconds before" call_tool "[true,0,false]" "0.1-6" "0.1-6" "4:270" ""
expect 0 "#1630: HyperMe alone lost it for good" call_tool "[false,0,true]" "0.1-6" "0.1-20" "" ""
expect 0 "#1630: away for over 2 s is red" call_tool "[false,0,true]" "0.1-6 8.2-16" "0.1-6" "6:270" "6:270:6.7"
expect 0 "#1630: away for just under 2 s passes" call_tool "[false,1,false]" "0.1-6 7.9-16" "0.1-6" "6:270" "6:270:6.7"
expect 0 "#1630: opened again and never back is red" call_tool "[false,0,true]" "0.1-6" "0.1-6" "6:270" "6:270:6.7"
expect 0 "#1630: a hole of 20 ms elsewhere is red" call_tool "[false,1,true]" "0.1-6 6.8-11 11.02-16" "0.1-6" "6:270" "6:270:6.7"
expect 0 "#1630: a hole of 20 ms in a call with nothing else is red" call_tool "[false,0,true]" "0.1-11 11.02-16" "0.1-20" "" ""
expect 0 "#1630: a swap beside no break does not count" call_tool "[false,0,true]" "0.1-6 6.8-16" "0.1-6" "6:270" "6:3:6.7"
expect 0 "#1630: a swap of another meeting does not count" call_tool "[false,0,true]" "0.1-6 6.8-16" "0.1-6" "6:270" "-60:270:-59"
expect 0 "#1630: nor is it a fault of this one" call_tool "[false,0,false]" "0.1-16" "0.1-20" "" "-60:270:-59"
says_elsewhere() { jq -e '.elsewhere == [-60]' "$scratch/call-tool/said.json" > /dev/null; }
expect 0 "#1630: but it is told" says_elsewhere
expect 0 "#1630: a break of 5.6 ms, which the log has as 5, counts" call_tool "[false,1,false]" "0.1-6 6.8-16" "0.1-6" "6:5.6" "6:5.6:6.7"
expect 0 "#1630: silence 0.3 s after the end of a break of 300 ms is its doing" call_tool "[false,1,false]" "0.1-6.6 7.5-16" "0.1-6 6.3-6.6" "6:300" "6:300:7.2"
expect 0 "#1630: with the break a hole of its own too" call_tool "[false,1,false]" "0.1-6 6.3-6.6 7.5-16" "0.1-6 6.3-6.6" "6:300" "6:300:7.2"
expect 0 "#1630: the 2 s count from the break" call_tool "[false,0,true]" "0.1-6 6.3-6.6 8.1-16" "0.1-6 6.3-6.6" "6:300" "6:300:7.2"
expect 0 "#1630: a hole longer than the break is not the break's" call_tool "[false,1,true]" "0.1-6 6.4-6.6 7.5-16" "0.1-6 6.3-6.6" "6:300" "6:300:7.2"
expect 0 "#1630: also when only the other still had it for those 0.3 s" call_tool "[false,1,false]" "0.1-6 7.5-16" "0.1-6 6.3-6.6" "6:300" "6:300:7.2"
expect 0 "#1630: silence 0.6 s after it is not" call_tool "[false,0,true]" "0.1-6.9 7.8-16" "0.1-6 6.3-6.9" "6:300" "6:300:7.5"
expect 0 "#1630: a second death the other program could not hear is red" call_tool "[false,1,true]" "0.1-5 5.8-10 10.9-16" "0.1-5" "5:270 10:300" "5:270:5.7 10:300:10.8"
could_not_vouch() { jq -e '.wrong | length == 1 and (.[0] | test("cannot vouch") and (test("still heard") | not))' "$scratch/call-tool/said.json" > /dev/null; }
expect 0 "#1630: and it says that it could not vouch, not that it heard" could_not_vouch
expect 0 "#1630: one swap mends one hole" call_tool "[false,1,true]" "0.1-6 6.8-7.2 7.9-16" "0.1-6" "6:270" "6:270:6.7"
expect 0 "#1630: another tone beside a repaired hole is red" call_tool "[false,1,true]" "0.1-6 6.8-16" "0.1-6" "6:270" "6:270:6.7" "python3 -I -c '
import array, math, wave
r = wave.open(\"them.wav\"); s = array.array(\"h\", r.readframes(r.getnframes())); r.close()
for i in range(int(6.9 * 16000), int(7 * 16000)): s[i] = int(3000 * math.cos(2 * math.pi * 880 * i / 16000))
w = wave.open(\"them.wav\", \"wb\"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000); w.writeframes(s.tobytes()); w.close()'"
for change in 'rm heard.jsonl' ': > heard.jsonl' 'sed -i.b "/\"breaks\"/d" heard.jsonl' 'sed -i.b "/\"ev\": \"break\"/d" heard.jsonl' \
  'sed -i.b "s/\"untimed\": 0/\"untimed\": 1/" heard.jsonl' 'echo "{\"ev\"" >> heard.jsonl' 'rm heard.wav'; do
  expect 0 "#1630: a log of breaks that does not count is red ($change)" call_tool "[false,0,true]" "0.1-6 6.8-16" "0.1-6" "6:270" "6:270:6.7" "$change"
  expect 0 "#1630: and is never the Mac's fault ($change)" call_tool "[false,0,true]" "0.1-6" "0.1-6" "6:270" "" "$change"
done
expect 0 "#1630: with no log of HyperMe's nothing was opened again" call_tool "[false,0,true]" "0.1-6 6.8-16" "0.1-6" "6:270" "6:270:6.7" "rm app.log"
expect 0 "#1630: a line of HyperMe's in other words is red, also with nothing lost" call_tool "[false,0,true]" "0.1-16" "0.1-20" "" "6:270:6.7" "sed -i.b 's/opening it again at/again at/' app.log"
# made_up_breaks <folder> <breaks> [death] [alone]: a call of 26 s with a dictation, on a Mac that drops all sound for
# each `<at>:<ms>`, as HyperMe writes it. It looks each 0.1 s, and joins what came if no more than 50 ms are missing
# in it; when over 50 ms are missing in the file, the next piece has them filled in first. The dictation is muted in
# place, from 8.2 to 14.4 s.
# death: `<at>:<opened again>`, from when the other's recording has only zeros. alone: a break of HyperMe's own.
made_up_breaks() {
  made_up_call "$1" "" "" "" "${5:-}" || return 1
  python3 -I - "$@" << 'PY'
import array, json, math, sys, wave
d, breaks, death, alone = (sys.argv[1:5] + ["", ""])[:4]
def pairs(text): return [tuple(map(float, x.split(":"))) for x in text.split()]
def write(name, rate, samples):
    with wave.open(f"{d}/{name}.wav", "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate); w.writeframes(array.array("h", samples).tobytes())
def tone(rate, hz, a, b): return [int(3000 * math.cos(2 * math.pi * hz * (a + i / rate))) for i in range(round((b - a) * rate))]
breaks, death = pairs(breaks), pairs(death)
gone = [(at, at + ms / 1000) for at, ms in breaks]
def mine(hz, gone):
    made, at, came = [0] * 1600, .1, []
    for a, b in [*sorted(gone), (26, 26)]:
        while at < a:
            look = math.floor((at - .037) * 10 + 1e-6)
            to = min(a, .037 + (look + 1) / 10)
            first = round(at * 16000)
            came.append((look, first, tone(16000, hz, first / 16000, round(to * 16000) / 16000)))
            at = to
        at = max(at, b)
    pieces = []
    for look, place, sound in came:
        if pieces and pieces[-1][0] == look and place - pieces[-1][1] - len(pieces[-1][2]) <= 800: pieces[-1][2].extend(sound)
        else: pieces.append((look, place, sound))
    for _, place, sound in pieces:
        if place > len(made) + 800: made += [0] * (place - len(made))
        made += sound
    return made
own = [(at, at + ms / 1000) for at, ms in pairs(alone)]
write("them", 16000, mine(440, gone + own + death))
me = mine(880, gone + own)
me[int(8.2 * 16000):int(14.4 * 16000)] = [0] * (int(14.4 * 16000) - int(8.2 * 16000))
write("me", 16000, me)
heard, said, at = [], [{"ev": "tap_first", "at": 100.5}], .5
for a, b in [*gone, (27, 27)]:
    lost = min((x for x, _ in death), default=99)
    heard += tone(48000, 440, at, min(a, max(at, lost))) + [0] * round(max(0, a - max(at, lost)) * 48000)
    if b > a: said.append({"ev": "break", "at": 100 + a, "ms": round((b - a) * 1000, 1), "frame": len(heard)})
    at = b
said.append({"ev": "breaks", "count": len(gone), "untimed": 0})
write("heard", 48000, heard)
open(f"{d}/heard.jsonl", "w").write("".join(json.dumps(x) + "\n" for x in said))
PY
}
# small_case <want> <name> <breaks> [death] [alone] [swaps] [change]: what both verdicts make of those files, read by
# the tools themselves.
small_case() {
  local small="$scratch/small" verdict made=yes
  made_up_breaks "$small" "$3" "${4:-}" "${5:-}" "${6:-}" && (cd "$small" && eval "${7:-}") || made=no
  for verdict in ${only_verdict:-own_file_verdict dictation_inside_verdict}; do
    # shellcheck disable=SC2329 # s5_case runs it
    small_files() {
      local n live_dir=.
      for n in them me; do live_tones "$small/$n.wav" > "$n.json"; done
      python3 -I "$root/rig/live/lost.py" call "$small/them.wav" "$small/me.wav" 1000000 "$small/heard.wav" "$small/heard.jsonl" "$small/app.log" 900 -6100 440 880 > lost.json
      cp lost.json "$scratch/small.json"
    }
    s5_case "$1" "#1630: $2 ($verdict, $made)" streams "$verdict" 'small_files'
    [ -z "${says:-}" ] || grep -qF "$says" "$scratch/s5.out" || fail "#1630: $2: it does not say '${says:-}' ($verdict): $(cat "$scratch/s5.out")"
  done
}
small_case 0 "a call with no break" ""
says="1 time(s), 14.8 ms in all" small_case 0 "a break of 14.8 ms that kills nothing" "5.3:14.8"
says="1 time(s), 69.7 ms in all" small_case 0 "one of 69.7 ms, which HyperMe fills in" "5:69.7"
says="3 time(s), 56.4 ms in all" small_case 0 "three of 18.2, 18.3 and 19.9 ms, filled in together" "5:18.2 5.05:18.3 5.1:19.9"
says="3 time(s), 56.4 ms in all" small_case 0 "the same three seconds apart, on both sides of the dictation" "4:18.2 6.2:18.3 16:19.9"
says="2 time(s), 59.8 ms in all" small_case 0 "45 and 14.8 ms" "4:45 6.2:14.8"
says="2 time(s), 57" small_case 0 "30 ms before the dictation and 27 after it" "7:30 16:27"
says="2 time(s), 55" small_case 0 "30 and 25, a whole number of waves, whose cut nobody can see" "7:30 16:25"
says="HyperMe had it back" small_case 0 "small ones right before a repaired death" "15.834:13.2 15.879:14 16:26.5 16.080:14.9" "16:16.75" "" "16:26.5:16.55"
says="2 time(s), 27.2 ms in all" small_case 0 "of them only the two before it count" "15.834:13.2 15.879:14 16:26.5 16.080:14.9" "16:16.75" "" "16:26.5:16.55"
says="1 time(s), 100" small_case 0 "one of 100 ms passes" "5:100"
small_case 1 "one of 101 ms is red" "5:101"
says="3 time(s), 258" small_case 0 "just under 1 % of the call passes" "4:86 6:86 18:86"
says="not measured: the Mac dropped more than 1 % of the call" small_case 3 "just over 1 % is not measured" "4:87 6:87 18:87"
says="3 time(s), 261" small_case 3 "and it says how much" "4:87 6:87 18:87"
small_case 1 "a red wins over it" "4:87 6:87 18:87" "" "20:69.7"
says="HyperMe had it back" small_case 0 "a repaired death's own hole does not count for the 1 %" "16:270" "16:16.95" "" "16:270:16.8"
# Each condition of the rule, not met.
only_verdict=own_file_verdict small_case 1 "a break of 14.8 ms in HyperMe alone is red" "" "" "5.3:14.8"
small_case 1 "one of 69.7 ms in HyperMe alone is red" "" "" "5:69.7"
small_case 1 "one the other program told a second later is red" "6.3:69.7" "" "5:69.7"
only_verdict=own_file_verdict small_case 1 "and so is a cut it told 1.3 s later" "5.3:14.8" "" "" "" 'sed -i.b "s/\"at\": 105.3,/\"at\": 106.6,/" heard.jsonl; grep -q 106.6 heard.jsonl'
small_case 1 "HyperMe misses 30 ms more there than was told" "5:69.7" "" "5.0697:30"
small_case 0 "8 ms more are the two clocks'" "5:69.7" "" "5.0697:8"
small_case 1 "two holes for one break" "5:69.7" "" "5.3:69.7"
small_case 1 "a break filled in before excuses nothing later" "5:69.7 6.3:14.8" "" "6.3148:45"
mine_change() { # <file> <python on its samples `s`>
  python3 -I - "$1.wav" "$2" << 'PY'
import array, math, sys, wave
with wave.open(sys.argv[1]) as w: s = array.array("h", w.readframes(w.getnframes()))
exec(sys.argv[2])
with wave.open(sys.argv[1], "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000); w.writeframes(s.tobytes())
PY
}
# HyperMe fills in after the cut, and no more than was missing.
small_case 1 "a filling with 20 ms more than was missing" "4:45 6.2:14.8" "" "6.2148:20"
small_case 1 "one that comes 0.2 s later than it can" "4:45 6.2:30" "" "" "" 'mine_change them "i = next(i for i in range(98000, 104000) if not any(s[i:i + 1200])); s[i:i + 4400] = s[i + 1200:i + 4400] + s[i:i + 1200]"'
small_case 1 "zeros of 40 ms after a cut, which it never fills in" "4:20 5.3:20" "" "" "" 'mine_change them "for i in range(86400, 87040): s[i] = 0"'
only_verdict=own_file_verdict small_case 1 "what was filled in during the dictation excuses nothing after it" "8.5:45 9.5:45 16:20" "" "" "" 'mine_change me "for i in range(257600, 258960): s[i] = 0"'
# On a whole second, where tones.py sees no cut.
small_case 1 "a cut of HyperMe's own on a whole second is red" "" "" "5:14.8"
small_case 1 "and in the call's file alone" "" "" "" "" 'mine_change them "del s[80000:80237]"'
small_case 1 "also with no readable log" "" "" "5:14.8" "" 'rm heard.jsonl'
only_verdict=own_file_verdict small_case 1 "and in the user's file alone" "" "" "" "" 'mine_change me "del s[80000:80237]"'
says="HyperMe had it back" small_case 0 "but not that of the break before a repaired death" "16:26.5" "16:16.75" "" "16:26.5:16.55"
small_case 0 "nor that of a stream that has just begun" "" "" "" "" 'mine_change them "s[:16000] = array.array(chr(104), [0] * 16000); del s[16100:16120]"'
heard_change() { # <python on `s`, the other's samples, at its break's frame `f`>
  python3 -I - "$1" << 'PY'
import array, json, math, sys, wave
f = [json.loads(x) for x in open("heard.jsonl")][1]["frame"]
with wave.open("heard.wav") as w: s = array.array("h", w.readframes(w.getnframes()))
exec(sys.argv[1])
with wave.open("heard.wav", "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(48000); w.writeframes(s.tobytes())
PY
}
small_case 1 "the other program had zeros right after it" "5:69.7" "" "" "" 'heard_change "for i in range(f + 480, f + 960): s[i] = 0"'
small_case 1 "or right before it" "5:69.7" "" "" "" 'heard_change "for i in range(f - 960, f - 480): s[i] = 0"'
small_case 1 "or another tone there" "5:69.7" "" "" "" 'heard_change "for i in range(f, f + 2400): s[i] = int(3000 * math.cos(2 * math.pi * 1000 * i / 48000))"'
only_verdict=own_file_verdict small_case 1 "a strange sound in the cut itself is red" "5.3:14.8" "" "" "" 'mine_change them "for i in range(84800, 85440): s[i] = int(3000 * math.cos(2 * math.pi * 1000 * i / 16000))"'
small_case 1 "and one in the same second" "5.3:14.8" "" "" "" 'mine_change them "for i in range(88000, 89600): s[i] = int(3000 * math.cos(2 * math.pi * 1000 * i / 16000))"'
small_case 1 "and a cut of HyperMe's own in the same second" "5.3:14.8" "" "5.7:14.8"
small_case 1 "also where two of the judged pieces meet" "5.3:14.8" "" "5.7148:14.8"
only_verdict=own_file_verdict small_case 1 "and in the user's file" "4.2:14.8" "" "" "" 'mine_change me "for i in range(70400, 72000): s[i] = int(3000 * math.cos(2 * math.pi * 1000 * i / 16000))"'
small_case 1 "with no readable log a filled break is red" "5:69.7" "" "" "" 'rm heard.jsonl'
only_verdict=own_file_verdict small_case 1 "and so is a cut" "5.3:14.8" "" "" "" 'rm heard.jsonl'
# frozen_tool <want: .bit, .swaps, whether something is wrong> <them> <me> <swaps>: all sound held from 6 to 6.2 s.
frozen_tool() {
  local d="$scratch/frozen-tool" got
  made_up_call "$d" "$2" "" "" "$4" "$3" || return 1
  python3 -I "$root/rig/live/lost.py" frozen "$d/them.wav" "$d/me.wav" 1000000 "$d/app.log" 900 -6100 106 106.2 440 880 > "$d/said.json" || return 1
  got=$(jq -c '[.bit, .swaps, (.wrong | length > 0)]' "$d/said.json")
  [ "$got" = "$1" ] || { cat "$d/said.json"; return 1; }
}
expect 0 "1293 AC-36: held, and HyperMe had it back" frozen_tool "[true,1,false]" "0.1-6 6.8-16" "0.1-6 6.28-16" "6:270:6.7"
expect 0 "1293 AC-36: a second death later, mended too" frozen_tool "[true,2,false]" "0.1-6 6.8-9 9.8-16" "0.1-6 6.28-16" "6:270:6.7 9:30:9.7"
expect 0 "1293 AC-36: today's app never has it back" frozen_tool "[true,0,true]" "0.1-6" "0.1-6 6.28-16" ""
expect 0 "1293 AC-36: opened again and never back" frozen_tool "[true,1,true]" "0.1-6" "0.1-6 6.28-16" "6:270:6.7"
expect 0 "1293 AC-36: back after over 2 s" frozen_tool "[true,1,true]" "0.1-6 8.2-16" "0.1-6 6.28-16" "6:270:6.7"
expect 0 "1293 AC-36: back with no swap" frozen_tool "[true,0,true]" "0.1-6 6.8-16" "0.1-6 6.28-16" ""
expect 0 "1293 AC-36: only the break itself is no bite" frozen_tool "[false,0,false]" "0.1-6 6.28-16" "0.1-6 6.28-16" ""
expect 0 "1293 AC-36: nothing at all is no bite" frozen_tool "[false,0,false]" "0.1-16" "0.1-16" ""
expect 0 "1293 AC-36: a swap with nothing lost is red" frozen_tool "[true,1,true]" "0.1-16" "0.1-16" "6:270:6.7"
expect 0 "1293 AC-36: a swap from before the hold is no bite" frozen_tool "[false,0,false]" "0.1-4 4.8-16" "0.1-16" "4:30:4.7"
expect 0 "1293 AC-36: nor is the end of its hole, if under 0.5 s of it is after the hold" frozen_tool "[false,0,false]" "0.1-5.6 6.3-16" "0.1-16" "5.6:30:6.2"
expect 0 "1293 AC-36: a hole elsewhere is red" frozen_tool "[true,1,true]" "0.1-6 6.8-11 11.02-16" "0.1-6 6.28-16" "6:270:6.7"
expect 0 "1293 AC-36: a microphone away for longer is red" frozen_tool "[true,1,true]" "0.1-6 6.8-16" "0.1-6 6.7-16" "6:270:6.7"
expect 0 "1293 AC-36: a microphone that never came back is red" frozen_tool "[true,1,true]" "0.1-6 6.8-16" "0.1-6" "6:270:6.7"
expect 0 "1293 AC-36: a microphone's hole elsewhere is red" frozen_tool "[true,1,true]" "0.1-6 6.8-16" "0.1-6 6.28-10 10.1-16" "6:270:6.7"
held_outside() { ! python3 -I "$root/rig/live/lost.py" frozen "$scratch/frozen-tool/them.wav" "$scratch/frozen-tool/me.wav" 1000000 "$scratch/frozen-tool/app.log" 900 -6100 114 114.2 440 880 2> /dev/null; }
expect 0 "1293 AC-36: held after the recording says nothing" held_outside
# The sound of a person's Mac is never held: both the script and the tool refuse, and nothing is asked of sudo.
freeze_refused() ( # <hosted: 0 or 1>
  : > "$scratch/freeze-asked"
  sudo() { echo "$*" >> "$scratch/freeze-asked"; [ "$1" = python3 ] && echo "1.0 1.2"; }
  if [ "$1" = 1 ]; then
    live_hosted() { return 1; }
    said=$(live_freeze 0.2) && return 1
    [[ "$said" == REFUSED:* ]] && [ ! -s "$scratch/freeze-asked" ]
  else
    live_hosted() { return 0; }
    [ "$(live_freeze 0.2)" = "1.0 1.2" ] && [ "$(cat "$scratch/freeze-asked")" = "python3 -I $root/rig/live/freeze.py 0.2" ]
  fi
)
expect 0 "#1630: the sound of a Mac that is not GitHub's is never held" freeze_refused 1
expect 0 "#1630: on GitHub's it is held once, for 0.2 s" freeze_refused 0
freeze_let_go() (
  : > "$scratch/freeze-asked"
  live_hosted() { return 0; }
  sudo() { echo "$*" >> "$scratch/freeze-asked"; return 1; }
  live_freeze 0.2 > /dev/null && return 1
  [ "$(tail -1 "$scratch/freeze-asked")" = "killall -CONT coreaudiod" ]
)
expect 0 "#1630: a hold that failed is let go" freeze_let_go
# The tool's own decision, with no process looked for: a model and a user.
freeze_allowed() {
  python3 -I -c 'import importlib.util, sys
spec = importlib.util.spec_from_file_location("freeze", sys.argv[1]); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
sys.exit(0 if (m.allowed("VirtualMac2,1", "runner"), m.allowed("Mac15,3", "runner"), m.allowed("VirtualMac2,1", "someone"), m.allowed("", "")) == (True, False, False, False) else 1)' "$root/rig/live/freeze.py"
}
expect 0 "#1630: freeze.py itself allows only GitHub's virtual Mac and its user" freeze_allowed
# From the hold to the verdict nobody but HyperMe opens a recording, and only one place holds the sound.
# shellcheck disable=SC2016 # the script's own words
freeze_alone() {
  local body
  body=$(sed -n '/^meeting_gets_its_sound_back() {$/,/^}$/p' "$here/scripts/rig-live-meetings.sh" | grep -v '^ *#')
  [ "$(grep -c live_freeze <<< "$body")" = 1 ] || return 1
  ! sed -n '/live_freeze/,$p' <<< "$body" | grep -qE 'live_beside|live_ear|live_listen|live_call_on|live_speak|live_dictate' \
    && ! grep -q live_beside <<< "$body" \
    && [ "$(cat "$here"/scripts/*.sh | grep -c 'rig/live/freeze.py" "\$1"')" = 1 ]
}
expect 0 "#1630: nobody else records from the hold to the verdict" freeze_alone
# The other program tells its breaks in the words that lost.py reads.
# shellcheck disable=SC2016 # Swift's own words
breaks_told() {
  local swift="$here/rig/probe/meet/Meet.swift"
  grep -qF 'emit("break", ["at": end, "ms": ((from - end) * 1e4).rounded() / 10, "frame": frames])' "$swift" \
    && grep -qF 'emit("breaks", ["count": tap.3.breaks, "untimed": tap.3.untimed])' "$swift" \
    && grep -qF '"at": AVAudioTime.seconds(forHostTime: time.pointee.mHostTime)' "$swift" \
    && grep -qF 'side.came(time.pointee, Int(b.frameLength)); side.take(b)' "$swift"
}
expect 0 "#1630: the other program tells its breaks as they are read" breaks_told
whole_tool() { # <want> <sound>
  lost_tool false "$2" "" || return 1
  [ "$(python3 -I "$root/rig/live/lost.py" whole "$scratch/lost-tool/them.wav" | jq -c '[.whole, (.silent | length)]')" = "$1" ]
}
expect 0 "#1630: a recording with its sound from start to end" whole_tool "[true,0]" "0.5-9.5"
expect 0 "#1630: one with a hole of 200 ms" whole_tool "[false,1]" "0.5-5 5.2-9.5"
expect 0 "#1630: one that lost it for good" whole_tool "[false,1]" "0.5-5"
expect 0 "#1630: one with nothing in it" whole_tool "[false,1]" ""
lost_unread() { : > "$scratch/lost-tool/bad.wav"; ! python3 -I "$root/rig/live/lost.py" whole "$scratch/lost-tool/bad.wav" 2> /dev/null; }
expect 0 "#1630: a file that cannot be read says nothing" lost_unread
s5_case 0 "1293 AC-5: the sign and the icon are red over the fixture and in full screen" meetsign recording_sign_verdict
s5_case 3 "1293 AC-5: an app that did not start is not measured" meetsign recording_sign_verdict 'rm started'
s5_case 1 "1293 AC-5: a Hyper that shows is red" meetsign recording_sign_verdict 'rm hyper'
s5_case 1 "1293 AC-5: a sign before the yes is red" meetsign recording_sign_verdict 'rm sign-none'
s5_case 1 "1293 AC-5: no full screen is red" meetsign recording_sign_verdict 'rm fullscreen.txt'
for n in window full; do
  s5_case 1 "1293 AC-5: nothing recorded is red ($n)" meetsign recording_sign_verdict "cp end.json $n.json"
  s5_case 1 "1293 AC-5: a sign that is not over the fixture is red ($n)" meetsign recording_sign_verdict "rm $n-over"
  s5_case 1 "1293 AC-5: a sign with no red is red ($n)" meetsign recording_sign_verdict "echo 3 > $n-reds"
  s5_case 1 "1293 AC-5: no picture of the sign is red ($n)" meetsign recording_sign_verdict "rm $n-reds"
  s5_case 1 "1293 AC-5: an icon that is not red is red ($n)" meetsign recording_sign_verdict "rm $n-icon"
  s5_case 1 "1293 AC-5: a sign that a click does not open is red ($n)" meetsign recording_sign_verdict "rm $n-opened"
  s5_case 1 "1293 AC-5: an Esc kept from the fixture is red ($n)" meetsign recording_sign_verdict ": > $n-keys.txt"
  s5_case 1 "1293 AC-5: an Esc that stops it is red ($n)" meetsign recording_sign_verdict "cp end.json $n-after.json"
  s5_case 1 "1293 AC-5: a focus lost to the sign is red ($n)" meetsign recording_sign_verdict "s5_state 0 1 4,0 4 > $n.state"
  s5_case 1 "1293 AC-5: a focus lost to the click is red ($n)" meetsign recording_sign_verdict "s5_state 1 0 4,0 4 > $n-clicked.state"
done
s5_case 1 "1293 AC-5: a sign that stays after the end is red" meetsign recording_sign_verdict 'rm sign-gone'
s5_case 1 "1293 AC-5: an icon red after the end is red" meetsign recording_sign_verdict 'rm icon-gone'

s5_case 0 "507 AC-75: the card's keys answer only after a click, and the letters reach the fixture" asks ask_keys_verdict
s5_case 3 "507 AC-75: no question card is not measured" asks ask_keys_verdict 'rm asked'
s5_case 1 "507 AC-34: keys typed into the fixture that answered are red" asks ask_keys_verdict 'cp told-answered.txt told-unclicked.txt'
s5_case 1 "507 AC-34: a letter the card kept from the fixture is red" asks ask_keys_verdict 's5_state 1 1 0,0 5 > unclicked.state'
s5_case 1 "507 AC-34: a digit for the card that reached the fixture is red" asks ask_keys_verdict 's5_state 1 1 0,0 7 > answered.state'
s5_case 1 "507 AC-33: a second digit at once that counted is red" asks ask_keys_verdict "sed 's/Monday/Monday, Friday/' told-next.txt > told-answered.txt"
s5_case 1 "507 AC-33: a key that answered the next card is red" asks ask_keys_verdict 'cp told-after.txt told-next.txt'
s5_case 1 "507 AC-75: a click that gave no keyboard is red" asks ask_keys_verdict 'echo no > clicked-2'
s5_case 1 "507 AC-34: a click back into the fixture that was not made is red" asks ask_keys_verdict 'rm clicked-back'
s5_case 1 "507 AC-34: a card that kept the keyboard after a real click in the fixture is red" asks ask_keys_verdict 's5_state 1 0 0,0 7 > back.state'
s5_case 1 "507 AC-75: an A that did not allow is red" asks ask_keys_verdict 'cp told-next.txt told-after.txt'
s5_case 1 "507 AC-75: a fixture not key after the ask is red" asks ask_keys_verdict 's5_state 1 0 0,0 9 > after.state'
s5_case 1 "507 AC-34: a card that kept the keyboard after a click elsewhere is red" asks ask_keys_verdict 'cp told-after.txt told-left.txt'
s5_case 1 "507 AC-34: a letter the card took after a click elsewhere is red" asks ask_keys_verdict 's5_state 1 1 0,0 7 > left.state'

s5_case 0 "507 R-45: one Esc in the fixture and nothing said is ok" esc real_esc_verdict
s5_case 1 "507 R-45: no Esc in the fixture is red, whatever the check saw" esc real_esc_verdict "echo 'keydown code=9' > keys.txt"
s5_case 1 "507 AC-46: an Esc the card should have taken is red" esc real_esc_verdict "echo 'keydown code=53' >> keys.txt"
s5_case 1 "507 R-45: no log of the fixture's keys is red" esc real_esc_verdict 'rm keys.txt'
s5_case 1 "507 AC-46: what the check said is red" esc real_esc_verdict 'echo "Esc stopped the run" > why.txt'
s5_case 1 "507 AC-46: a check that did not run is red" esc real_esc_verdict 'rm ran'
s5_case 0 "507-check-it AC-12a: a check that ran and says nothing is ok" page deep_live_verdict
s5_case 1 "507-check-it AC-12a: what the check said is red" page deep_live_verdict 'echo "the folder is not in the config" > why.txt'
s5_case 1 "507-check-it AC-12a: a check that did not run is red" page deep_live_verdict 'rm ran'
s5_case 0 "507-check-it AC-17a: five key-downs, the middle one 48 ms, are ok" page deep_dictation_verdict
s5_case 1 "507-check-it AC-17a: a middle one of 51 ms is red" page deep_dictation_verdict "printf '%s\\n' 31 90 51 40 62 > key.txt"
s5_case 1 "507-check-it AC-17a: four key-downs are red" page deep_dictation_verdict "sed -i.bak 1d key.txt"
s5_case 1 "507-check-it AC-17a: a dictation that is not whole is red" page deep_dictation_verdict 'echo "dictation 2: it is not whole" > why.txt'
esc_set_up_failed() { # the reason is a folder up, and the check's own folder was never made
  mkdir -p "$scratch/esc-none" && echo "the driver did not answer" > "$scratch/esc-none/why.txt"
  real_esc_verdict "$scratch/esc-none/deep_draft_esc_key_stops" | grep -q "the driver did not answer"
}
expect 0 "507 AC-46: a set-up that failed says why" esc_set_up_failed
# With a card that holds no Esc, as in a copy without the keys switch, each check says so and presses none.
# Not the fifth, deep_ask_during_a_dictation_leaves_its_esc: its Esc is the dictation's, not a card's.
# esc_not_the_dictations below is its own.
esc_needs_keys() {
  local c said
  for c in deep_draft_esc_key_stops deep_draft_esc_after_a_dictation_leaves_the_run \
    deep_draft_esc_after_another_card_leaves_the_run deep_ask_esc_key_answers_only_the_ask; do
    rm -f "$scratch/esc-pressed"
    said=$(
      # shellcheck disable=SC2329 # these are called by the check, "$c"
      {
        until_n() { shift; "$@"; }
        deep_running() { :; }
        deep_run() { :; }
        ask_up() { :; }
        record_count() { echo 0; }
        deep_agent() { echo "$scratch"; }
        pill_text() { echo "Keys need Accessibility"; }
        js() { echo false; }
        real_esc() { : > "$scratch/esc-pressed"; }
      }
      "$c"
    )
    if [[ "$said" != *"holds no Esc"* ]] || [ -e "$scratch/esc-pressed" ]; then echo "$c: $said"; return 1; fi
  done
}
expect 0 "507 R-45: a copy that holds no keys is red in each check of a real Esc" esc_needs_keys
# esc_not_the_dictations <y|n>: what the fifth says when everything else went well and the dictation was
# written (y), as when it ended by itself and no Esc reached it, or was not (n).
esc_not_the_dictations() {
  local written=$1
  # shellcheck disable=SC2329 # these are called by the check
  {
    sleep() { :; }
    until_n() { shift; "$@"; }
    until_fast() { shift; "$@"; }
    record_count() { echo 0; }
    newest_done() { echo 1; }
    newer_done() { [ "$written" = y ]; }
    deep_agent() { echo "$scratch"; }
    deep_run_begins() { :; }
    deep_hold() { :; }
    dictating() { :; }
    not_dictating() { :; }
    ask_gone() { :; }
    ask_up() { :; }
    deep_quiet() { return 1; }
    deep_told() { :; }
    deep_told_has() { :; }
    press_pill() { :; }
    real_esc() { :; }
    ask_ends() { echo "$1"; }
  }
  deep_ask_during_a_dictation_leaves_its_esc
}
esc_written() { [ "$(esc_not_the_dictations y)" = "the cancelled dictation was written" ] && [ -z "$(esc_not_the_dictations n)" ]; }
expect 0 "507 R-31a: a dictation that ended by itself, and not by the Esc, is red" esc_written

s5_case 0 "5.4: a letter reaches the fixture, the panel says Click to choose, a ↓ after it reaches the fixture" release panel_keys_release_verdict
s5_case 3 "5.4: no panel opened is not measured" release panel_keys_release_verdict 'rm opened.jsonl'
s5_case 1 "5.4: the letter held by the panel is red" release panel_keys_release_verdict "echo 'keydown code=125' > keys.txt"
s5_case 1 "5.4: the ↓ after the letter held by the panel is red" release panel_keys_release_verdict "echo 'keydown code=0' > keys.txt"
s5_case 1 "5.4: no Click to choose after the letter is red" release panel_keys_release_verdict ': > letgo.jsonl'
s5_case 1 "5.4: no log of the fixture's keys is red" release panel_keys_release_verdict 'rm keys.txt'

s5_case 0 "1291 AC-7: the first keys reach the fixture, and after the pointer ↵ joins" first first_key_verdict
s5_case 3 "1291 AC-7: an app that did not start is not measured" first first_key_verdict 'rm started'
s5_case 1 "1291 AC-7: an Esc the alert took is red" first first_key_verdict "echo 'keydown code=36' > alone-keys.txt"
s5_case 1 "1291 AC-7: an alert the keys put away is red" first first_key_verdict 'echo nothing > alone.txt'
s5_case 1 "1291 AC-7: an alert with keys after a first key is red" first first_key_verdict 'echo Call 0 > keyed.txt'
s5_case 1 "1291 AC-7: a meeting joined with nobody there is red" first first_key_verdict 'echo 1 > early'
s5_case 1 "1291 AC-7: an ↵ that never joins is red" first first_key_verdict 'echo 0 > joined'
s5_case 1 "1291 AC-7: an ↵ that joins and reaches the fixture is red" first first_key_verdict "echo 'keydown code=36' > taken-keys.txt"
s5_case 0 "1291 AC-35: the ↵ after a dictation reaches the fixture, and 40 s later joins" dictation enter_after_dictation_verdict
s5_case 3 "1291 AC-35: an app that did not start is not measured" dictation enter_after_dictation_verdict 'rm started'
s5_case 1 "1291 AC-35: a dictation only copied is red" dictation enter_after_dictation_verdict 'echo copied > outcome.txt'
s5_case 1 "1291 AC-35: an ↵ the alert took is red" dictation enter_after_dictation_verdict ': > after-keys.txt'
s5_case 1 "1291 AC-35: a meeting joined by that ↵ is red" dictation enter_after_dictation_verdict 'echo 1 > early'
s5_case 1 "1291 AC-35: no alert that takes ↵ later is red" dictation enter_after_dictation_verdict 'rm taken-keys.txt'
s5_case 0 "1291 AC-20: digits are the alert's only while Later is open" digits later_digits_verdict
s5_case 3 "1291 AC-20: an app that did not start is not measured" digits later_digits_verdict 'rm started'
s5_case 1 "1291 AC-20: a digit taken before ⌘K is red" digits later_digits_verdict ': > before-keys.txt'
s5_case 1 "1291 AC-20: a ⌘K that opens nothing is red" digits later_digits_verdict 'cp letter.txt opened.txt'
s5_case 1 "1291 AC-20: a ⌘K that reaches the fixture is red" digits later_digits_verdict "echo 'keydown code=40' > opened-keys.txt"
s5_case 1 "1291 AC-20: a letter the alert took is red" digits later_digits_verdict "echo 'keydown code=19' > letter-keys.txt"
s5_case 1 "1291 AC-20: a digit taken after the letter is red" digits later_digits_verdict "echo 'keydown code=0' > letter-keys.txt"
s5_case 1 "1291 AC-20: choices open after the letter are red" digits later_digits_verdict 'cat opened.txt >> letter.txt'
s5_case 1 "1291 AC-20: a to-do put off after the letter is red" digits later_digits_verdict 'rm kept'
s5_case 1 "1291 AC-20: the alert's digit in the fixture is red" digits later_digits_verdict "echo 'keydown code=19' > taken-keys.txt"
s5_case 1 "1291 AC-20: a to-do not put off is red" digits later_digits_verdict 'echo 0 > moved'
s5_case 1 "1291 AC-20: no log of the fixture's keys is red" digits later_digits_verdict 'rm taken-keys.txt'
s5_case 0 "1361 AC-4: a pointer holds the Done card, and one that rests does not" pointer done_card_held_verdict
s5_case 3 "1361 AC-4: an app that did not start is not measured" pointer done_card_held_verdict 'rm started'
s5_case 1 "1361 AC-4: a card gone under the pointer is red" pointer done_card_held_verdict 'echo nothing > on.txt'
s5_case 1 "1361 AC-3: a card that never held ⌘Z is red" pointer done_card_held_verdict 'rm held'
s5_case 1 "1361 AC-4: a line that runs on is red" pointer done_card_held_verdict 'rm stopped'
s5_case 1 "1361 AC-3: a ⌘Z the card kept after 10 s is red" pointer done_card_held_verdict ': > on-keys.txt'
s5_case 1 "1361 AC-3: a ⌘Z that undid after 10 s is red" pointer done_card_held_verdict 'rm kept'
s5_case 1 "1361 AC-4: a card that goes with that ⌘Z is red" pointer done_card_held_verdict 'rm up'
s5_case 1 "1361 AC-4: a card that never leaves is red" pointer done_card_held_verdict 'rm left'
s5_case 1 "1361 AC-4a: a card held by a pointer that rests is red" pointer done_card_held_verdict 'echo 30 > still'
s5_case 1 "1361 AC-4a: no second card is red" pointer done_card_held_verdict 'rm still'
s5_case 0 "1361 AC-5: ⌘Z after a dictation is the fixture's" undo undo_after_dictation_verdict
s5_case 3 "1361 AC-5: an app that did not start is not measured" undo undo_after_dictation_verdict 'rm started'
s5_case 1 "1361 AC-5: a card that never held ⌘Z is red" undo undo_after_dictation_verdict 'rm held'
s5_case 1 "1361 AC-5: a dictation only copied is red" undo undo_after_dictation_verdict 'echo copied > outcome.txt'
s5_case 1 "1361 AC-5: a card that still shows ⌘Z is red" undo undo_after_dictation_verdict 'echo yes > shown'
s5_case 1 "1361 AC-5: a ⌘Z the card took is red" undo undo_after_dictation_verdict ': > after-keys.txt'
s5_case 1 "1361 AC-5: a put-off undone is red" undo undo_after_dictation_verdict 'rm kept'
s5_case 1 "1361 AC-5: a card gone is red" undo undo_after_dictation_verdict 'rm up'
s5_case 0 "1291 AC-20: a click on a choice puts the to-do off" pick later_pick_verdict
s5_case 3 "1291 AC-20: a click on a choice in an app that did not start is not measured" pick later_pick_verdict 'rm started'
s5_case 1 "1291 AC-20: a click on choices that never opened is red" pick later_pick_verdict 'cp after.txt opened.txt'
s5_case 1 "1291 AC-20: a click that puts nothing off is red" pick later_pick_verdict 'rm moved'
s5_case 1 "1291 AC-20: a click on a choice that takes the focus is red" pick later_pick_verdict 's5_state 0 0 4,0 4 > after.state'
s5_case 0 "1291 AC-20: a click elsewhere closes the choices and reaches the fixture" elsewhere later_elsewhere_verdict
s5_case 3 "1291 AC-20: a click elsewhere in an app that did not start is not measured" elsewhere later_elsewhere_verdict 'rm started'
s5_case 1 "1291 AC-20: choices that never opened before the click elsewhere are red" elsewhere later_elsewhere_verdict 'cp after.txt opened.txt'
s5_case 1 "1291 AC-20: a click elsewhere that was not made is red" elsewhere later_elsewhere_verdict 'rm clicked'
s5_case 1 "1291 AC-20: choices open after the click elsewhere are red" elsewhere later_elsewhere_verdict 'cat opened.txt >> after.txt'
s5_case 1 "1291 AC-20: an alert that keeps its keys after the click elsewhere is red" elsewhere later_elsewhere_verdict 'echo Task 4 > after.txt'
s5_case 1 "1291 AC-20: a to-do put off by the click elsewhere is red" elsewhere later_elsewhere_verdict 'rm kept'
s5_case 1 "1291 AC-20: a click that does not reach the fixture is red" elsewhere later_elsewhere_verdict 'cp before.state after.state'
s5_case 1 "1291 AC-20: a caret already away from the start proves nothing" elsewhere later_elsewhere_verdict 'cp after.state before.state'
s5_case 0 "1291: ⇧↵ 2 and ⇧↵ 6 thursday ↵ put a to-do off, ⌘Z brings it back, none in the fixture" remind panel_remind_keys_verdict
s5_case 3 "1291: no panel opened is not measured" remind panel_remind_keys_verdict 'rm opened.jsonl'
s5_case 1 "1291: no choices after ⇧↵ is red" remind panel_remind_keys_verdict ': > menu2.jsonl'
s5_case 1 "1291: a to-do 2 did not put off is red" remind panel_remind_keys_verdict 'cp undone.jsonl put.jsonl'
s5_case 1 "1291: a to-do in neither list after ⌘Z is red" remind panel_remind_keys_verdict ': > undone.jsonl'
s5_case 1 "1291: a to-do ⌘Z left put off is red" remind panel_remind_keys_verdict 'cp thursday.jsonl restored.jsonl'
s5_case 1 "1291: a field without the cursor is red" remind panel_remind_keys_verdict 'sed -i.bak s/true/false/ field.jsonl'
s5_case 1 "1291: a day that landed elsewhere is red" remind panel_remind_keys_verdict 'cp field.jsonl typed.jsonl'
s5_case 1 "1291: a day ↵ did not take is red" remind panel_remind_keys_verdict 'cp undone.jsonl thursday.jsonl'
s5_case 1 "1291: a digit that reached the fixture is red" remind panel_remind_keys_verdict "echo 'keydown code=19' > keys.txt"
s5_case 1 "1291: no log of the fixture's keys is red" remind panel_remind_keys_verdict 'rm keys.txt'

s5_case 0 "AC-10: the box takes the cursor, keeps its text through ⌘2, Tab and ⌘4, and lets go on Esc" box panel_ask_box_cursor_verdict
s5_case 3 "AC-10: no panel opened is not measured" box panel_ask_box_cursor_verdict 'rm opened.jsonl'
s5_case 1 "AC-10: no ask box in the panel is red" box panel_ask_box_cursor_verdict "echo '{\"id\":\"tab:todo\"}' > opened.jsonl"
s5_case 1 "AC-10: a click in the box that gave it no cursor is red" box panel_ask_box_cursor_verdict "echo '{\"id\":\"ask\",\"focused\":false}' > focused.jsonl"
s5_case 1 "AC-10: letters that did not land in the box are red" box panel_ask_box_cursor_verdict "echo '{\"id\":\"ask\",\"value\":\"\",\"focused\":true}' > typed.jsonl"
s5_case 1 "AC-10: a letter that reached the fixture is red" box panel_ask_box_cursor_verdict "echo 'keydown code=0' > keys.txt"
s5_case 1 "AC-10: ⌘2 that did not show Chat is red" box panel_ask_box_cursor_verdict "printf '{\"id\":\"tab:todo\",\"value\":1}\n{\"id\":\"ask\",\"value\":\"aa\",\"focused\":true}\n' > chat.jsonl"
s5_case 1 "AC-10: ⌘2 that lost the box's text is red" box panel_ask_box_cursor_verdict "printf '{\"id\":\"tab:chat\",\"value\":1}\n{\"id\":\"ask\",\"value\":\"\",\"focused\":true}\n' > chat.jsonl"
s5_case 1 "AC-10: Tab that moved the cursor out of the box is red" box panel_ask_box_cursor_verdict "printf '{\"id\":\"tab:chat\",\"value\":1}\n{\"id\":\"ask\",\"value\":\"aa\",\"focused\":false}\n' > tab.jsonl"
s5_case 1 "AC-10: ⌘4 that changed the tab is red" box panel_ask_box_cursor_verdict "printf '{\"id\":\"tab:dictations\",\"value\":1}\n{\"id\":\"ask\",\"value\":\"aa\",\"focused\":true}\n' > cmd4.jsonl"
s5_case 1 "AC-10: Tab that reached the fixture is red" box panel_ask_box_cursor_verdict "echo 'keydown code=48' > keys.txt"
s5_case 1 "AC-10: the box still holding the cursor after Esc is red" box panel_ask_box_cursor_verdict "echo '{\"id\":\"ask\",\"value\":\"aa\",\"focused\":true}' > released.jsonl"
s5_case 1 "AC-10: Esc that cleared the box's text is red" box panel_ask_box_cursor_verdict "echo '{\"id\":\"ask\",\"value\":\"\",\"focused\":false}' > released.jsonl"
s5_case 1 "AC-10: the fixture not key after Esc in the box is red" box panel_ask_box_cursor_verdict "s5_state 1 0 4,0 4 > released.state"
s5_case 1 "AC-10: a second Esc that left the panel open is red" box panel_ask_box_cursor_verdict 'rm gone'
s5_case 1 "AC-10: the box that no longer takes the cursor after closes and opens is red" box panel_ask_box_cursor_verdict "echo '{\"id\":\"ask\",\"focused\":false}' > cycle-3.jsonl"

s5_case 0 "#1107: ⌥Space opens with the cursor in the box, and after Esc a letter lands in the fixture" escape panel_esc_back_verdict
s5_case 3 "#1107: no panel after ⌥Space is not measured" escape panel_esc_back_verdict 'rm opened.jsonl'
s5_case 1 "#1107: ⌥Space without the cursor in the box is red" escape panel_esc_back_verdict "echo '{\"id\":\"ask\",\"focused\":false}' > opened.jsonl"
s5_case 1 "#1107: the letter after Esc not in the fixture's field is red" escape panel_esc_back_verdict "s5_state 1 1 4,0 4 > after.state"
s5_case 1 "#1107: the fixture not key after Esc is red" escape panel_esc_back_verdict "s5_state 0 0 5,0 5 > after.state"
s5_case 1 "#1107: an unread text length is red" escape panel_esc_back_verdict ': > before.state'
s5_case 1 "#1107: the letter not received by the fixture is red" escape panel_esc_back_verdict ': > keys.txt'

s5_case 0 "#1493: ⌥Space changes nothing in the fixture, with a caret and with a selection" held panel_shortcut_held_verdict
s5_case 3 "#1493: no panel after ⌥Space is not measured" held panel_shortcut_held_verdict 'rm held-caret/opened.jsonl'
s5_case 3 "#1493: nothing selected before is not measured" held panel_shortcut_held_verdict 's5_state 1 1 3,0 3 > held-selection/before.state'
s5_case 1 "#1493: a space bar that reached the fixture is red" held panel_shortcut_held_verdict "echo 'keydown code=49' > held-caret/keys.txt"
s5_case 1 "#1493: a space typed at the caret is red" held panel_shortcut_held_verdict "printf 'aaa ' > held-caret/value-after.txt"
s5_case 1 "#1493: a selection replaced by the space is red" held panel_shortcut_held_verdict "printf ' a' > held-selection/value-after.txt"
s5_case 1 "#1493: a selection lost is red" held panel_shortcut_held_verdict 's5_state 1 1 3,0 3 > held-selection/after.state'
s5_case 1 "#1493: a second ⌥Space that leaves the panel open is red" held panel_shortcut_held_verdict 'rm held-caret/gone'
s5_case 1 "#1493: the fixture not key after it is red" held panel_shortcut_held_verdict 's5_state 1 0 3,0 3 > held-caret/after.state'
s5_case 1 "#1493: no log of the fixture's keys is red" held panel_shortcut_held_verdict 'rm held-caret/keys.txt'
s5_case 1 "#1493: a space bar that reached the fixture as ⌥Space closed the panel is red" held panel_shortcut_held_verdict "echo 'keydown code=49' > held-click/keys.txt"
s5_case 1 "#1493: a space left in the ask box is red" held panel_shortcut_held_verdict "echo '{\"id\":\"ask\",\"value\":\" \"}' > held-click/opened.jsonl"
s5_case 1 "#1493: a space typed into the password is red" held panel_shortcut_held_verdict 's5_secure 4 > held-secure/after.state'
s5_case 1 "#1493: the cursor gone from the password field is red" held panel_shortcut_held_verdict "sed 's/responder=secure/responder=none/' held-secure/before.state > held-secure/after.state"
s5_case 3 "#1493: the password field without the cursor before is not measured" held panel_shortcut_held_verdict 's5_state 1 1 3,0 3 > held-secure/before.state'
s5_case 3 "#1493: no panel over the password field is not measured" held panel_shortcut_held_verdict 'rm held-secure/opened.jsonl'
s5_case 1 "#1493: a repeat of the held key that reached the fixture is red" held panel_shortcut_held_verdict "echo 'keydown code=49' > held-repeat/keys.txt"
s5_case 3 "#1493: no panel after the held key is not measured" held panel_shortcut_held_verdict 'rm held-repeat/opened.jsonl'
s5_case 1 "#1493: repeats of the held key typed in the ask box are red" held panel_shortcut_held_verdict "echo '{\"id\":\"ask\",\"value\":\" \"}' > held-repeat/opened.jsonl"
s5_case 1 "#1493: ⇧⌥Space held back is red" held panel_shortcut_held_verdict ': > held-caret/shift.txt'
s5_case 1 "#1493: ⇧⌥Space that opens the panel is red" held panel_shortcut_held_verdict 'echo yes > held-caret/shift-panel'
s5_case 1 "#1493: a held key that opened and closed the panel again and again is red" held panel_shortcut_held_verdict "echo '[{\"what\":\"closed\"},{\"what\":\"closed\"}]' > held-repeat/panel-log.json"
s5_case 1 "#1493: a panel log that was not read is red" held panel_shortcut_held_verdict ': > held-secure/panel-log.json'
s5_case 1 "#1493: the same space in the ask box at every ⌥Space is red" held panel_shortcut_held_verdict "for n in caret selection click repeat secure; do echo '{\"id\":\"ask\",\"value\":\" \"}' > held-\$n/opened.jsonl; done"
s5_case 3 "#1493: no panel to compare the ask box with is not measured" held panel_shortcut_held_verdict 'rm held-base/opened.jsonl'
s5_case 3 "#1493: a password field where macOS still sends keys to listeners is not measured" held panel_shortcut_held_verdict 's5_secure 3 0 > held-secure/before.state'
s5_case 1 "#1493: a plain space held back is red" held panel_shortcut_held_verdict ': > held-selection/plain.txt'

s5_case 0 "5.5: a click in the fixture's field closes the panel and puts the caret there" outside panel_click_outside_verdict
s5_case 3 "5.5: no panel opened is not measured" outside panel_click_outside_verdict 'rm opened.jsonl'
s5_case 1 "5.5: the panel still open after the click is red" outside panel_click_outside_verdict 'rm gone'
s5_case 1 "5.5: the fixture not key after the click is red" outside panel_click_outside_verdict "s5_state 1 0 0,0 5 > after.state"
s5_case 1 "5.5: the caret not where the click was is red" outside panel_click_outside_verdict "s5_state 1 1 5,0 5 > after.state"

s5_case 3 "5.5: a caret at the start of an empty field is not measured" outside panel_click_outside_verdict "s5_state 1 1 0,0 0 > after.state"
s5_case 0 "#1256: a click outside closes the panel after each way of opening it" ways panel_outside_ways_verdict
s5_case 3 "#1256: a way that was not run is not measured" ways panel_outside_ways_verdict 'rm hidden/opened.jsonl'
s5_case 1 "#1256: the panel left open after one way is red" ways panel_outside_ways_verdict 'rm drag/gone'
s5_case 1 "#1256: a drag that closes the panel is red" ways panel_outside_ways_verdict 'touch drag/dragged-shut'
s5_case 3 "#1256: a caret at the start of an empty field is not measured" ways panel_outside_ways_verdict 's5_state 1 1 0,0 0 > hidden/after.state'
s5_case 1 "#1256: a way that is red is red though another was not run" ways panel_outside_ways_verdict 'rm shortcut/gone hidden/opened.jsonl'
s5_case 1 "#1256: a Draft that did not come back is red" ways panel_outside_ways_verdict 'rm returned/back'
s5_case 0 "#1271: after Esc and a click on Hyper the window, Rust and Hyper agree, each round" again panel_again_verdict
s5_case 3 "#1271: no panel opened is not measured" again panel_again_verdict 'rm opened.jsonl'
s5_case 3 "#1271: a panel that opened again in only one round is not measured" again panel_again_verdict 'sed -i.bak "2,8s/window=yes rust=true hyper=true/window=no rust=false hyper=false/" rounds.txt'
s5_case 1 "#1271: ⌥Space at the end without the cursor in the box is red" again panel_again_verdict "echo '{\"id\":\"ask\",\"focused\":false}' > box.jsonl"
s5_case 1 "#1271: no window while Rust holds the panel for open is red" again panel_again_verdict 'sed -i.bak "3s/window=yes/window=no/" rounds.txt'
s5_case 1 "#1271: a window Rust holds for closed is red" again panel_again_verdict 'sed -i.bak "3s/rust=true/rust=false/" rounds.txt'
s5_case 1 "#1271: Hyper told of a panel that is not open is red" again panel_again_verdict 'sed -i.bak "6s/hyper=false/hyper=true/" rounds.txt'
s5_case 1 "#1271: a round not read is red" again panel_again_verdict 'sed -i.bak 8d rounds.txt'
s5_case 1 "#1271: an answer that could not be read is red" again panel_again_verdict 'sed -i.bak "6s/rust=false/rust=/" rounds.txt'
s5_case 1 "#1271: a panel that does not close at the end is red" again panel_again_verdict 'rm gone'
s5_case 1 "#1271: a letter that did not reach the fixture at the end is red" again panel_again_verdict "s5_state 1 1 0,0 5 > after.state"
s5_case 1 "#1271: the fixture not key at the end is red" again panel_again_verdict "s5_state 1 0 1,0 6 > after.state"

# Issue 561, AC-9: a dictation with the panel open, not key, pastes into the fixture.
pastes() { # <setup in the folder>: the verdict on a good folder after it
  local d="$scratch/s5-paste" got=0
  rm -rf "$d"
  mkdir -p "$d"
  printf '{"id":"tab:todo","value":1}\n' > "$d/opened.jsonl"
  printf '{"id":"tab:todo","value":1}\n' > "$d/after.jsonl"
  printf 'Remind me.' > "$d/value.txt"
  echo pasted > "$d/outcome.txt"
  if [ -n "${1:-}" ]; then (cd "$d" && eval "$1"); fi
  panel_dictation_pastes_verdict "$d" "Remind me." > "$scratch/s5.out" 2>&1 || got=$?
  echo "$got"
}
paste_case() { # <want> <name> [setup]
  local got
  got=$(pastes "${3:-}")
  if [ "$got" = "$1" ]; then pass "$2"; else fail "$2 (status $got; it said: $(tr '\n' ' ' < "$scratch/s5.out" | head -c 300))"; fi
}
paste_case 0 "issue 561: a dictation with the panel open, not key, is pasted into the fixture"
paste_case 3 "issue 561: no panel opened is not measured" 'rm opened.jsonl'
paste_case 1 "issue 561: words only copied (the field empty) are red" ': > value.txt'
paste_case 1 "issue 561: a dictation that ended copied is red" 'echo copied > outcome.txt'
paste_case 1 "issue 561: the panel gone during the dictation proves nothing" ': > after.jsonl'
# #1266 AC-6: the same verdict, and the main thread must have been held.
busy_paste() { # <want> <name> <key-state.json> [setup]
  local got=0 d="$scratch/s5-paste"
  pastes "${4:-}" > /dev/null
  echo "$3" > "$d/key-state.json"
  panel_busy_paste_verdict "$d" "Remind me." > "$scratch/s5.out" 2>&1 || got=$?
  if [ "$got" = "$1" ]; then pass "$2"; else fail "$2 (status $got; it said: $(tr '\n' ' ' < "$scratch/s5.out" | head -c 300))"; fi
}
busy_paste 0 "#1266: words pasted with the main thread held are green" '{"held_main":true}'
busy_paste 1 "#1266: a main thread that was not held proves nothing" '{"held_main":false}'
busy_paste 1 "#1266: words only copied with the main thread held are red" '{"held_main":true}' ': > value.txt; echo copied > outcome.txt'
busy_paste 3 "#1266: no panel opened is not measured" '{"held_main":true}' 'rm opened.jsonl'
paste_case 1 "issue 561: an unread field is red" 'rm value.txt'

# Issue 561: with the rig saying the native panel is key, a dictation is only copied.
held() { # <want> <name> [setup]
  local d="$scratch/s5-key" got=0
  rm -rf "$d"
  mkdir -p "$d"
  echo yes > "$d/override"
  echo yes > "$d/dictated"
  : > "$d/value.txt"
  echo copied > "$d/outcome.txt"
  mkdir -p "$d/paste"
  echo pasted > "$d/paste/outcome.txt"
  if [ -n "${3:-}" ]; then (cd "$d" && eval "$3"); fi
  panel_key_holds_paste_verdict "$d" "$d/paste" > "$scratch/s5.out" 2>&1 || got=$?
  if [ "$got" = "$1" ]; then pass "$2"; else fail "$2 (status $got; it said: $(tr '\n' ' ' < "$scratch/s5.out" | head -c 300))"; fi
}
held 0 "issue 561: with a key panel the dictation is only copied, the field empty"
held 1 "issue 561: words pasted with a key panel are red" "printf 'Remind me.' > value.txt"
held 1 "issue 561: a dictation that ended pasted with a key panel is red" 'echo pasted > outcome.txt'
held 1 "issue 561: no override taken proves nothing" 'rm override'
held 1 "issue 561: no dictation proves nothing" 'rm dictated'
held 1 "issue 561: an unread field is red" 'rm value.txt'
held 3 "issue 561: a run whose paste step did not paste is not measured" 'echo copied > paste/outcome.txt'
held 3 "issue 561: a run with no paste step outcome is not measured" 'rm paste/outcome.txt'

# #1390: an app busy when the ⌘V comes reads the clipboard late, and still gets the dictation.
late_paste() { # <want> <name> [setup]
  local d="$scratch/s5-late" got=0
  rm -rf "$d"
  mkdir -p "$d"
  echo 'slow-paste sent=7 read=7' > "$d/held.txt"
  printf 'Remind me.' > "$d/value.txt"
  echo pasted > "$d/outcome.txt"
  echo old > "$d/clip-before.txt"
  echo old > "$d/clip-after.txt"
  if [ -n "${3:-}" ]; then (cd "$d" && eval "$3"); fi
  busy_app_paste_verdict "$d" "Remind me." > "$scratch/s5.out" 2>&1 || got=$?
  if [ "$got" = "$1" ]; then pass "$2"; else fail "$2 (status $got; it said: $(tr '\n' ' ' < "$scratch/s5.out" | head -c 300))"; fi
}
late_paste 0 "#1390: a busy app that gets the words, the clipboard back after, is green"
late_paste 3 "#1390: no held ⌘V is not measured" ': > held.txt'
late_paste 1 "#1390: a clipboard changed while the app was busy is red" 'echo "slow-paste sent=7 read=8" > held.txt'
late_paste 1 "#1390: the old clipboard pasted instead is red" 'printf old > value.txt'
late_paste 1 "#1390: nothing pasted is red" ': > value.txt'
late_paste 1 "#1390: an unread field is red" 'rm value.txt'
late_paste 1 "#1390: a dictation only copied is red" 'echo copied > outcome.txt'
late_paste 1 "#1390: a clipboard that did not come back is red" 'echo "Remind me." > clip-after.txt'
late_paste 1 "#1390: an unread clipboard proves nothing" ': > clip-before.txt; : > clip-after.txt'

# #1390 AC-3: something copied during the wait.
d="$scratch/s5-copied"
mkdir -p "$d"
copy_not_measured() { local got=0; copy_kept_verdict "$1" || got=$?; [ "$got" -eq 3 ]; }
expect 0 "#1390: no dictation to copy after is not measured" copy_not_measured "$d"
echo new > "$d/copied.txt"; echo new > "$d/clip-after.txt"
expect 0 "#1390: a copy after the dictation that stays is green" copy_kept_verdict "$d"
echo old > "$d/clip-after.txt"
expect 1 "#1390: a copy overwritten by the old clipboard is red" copy_kept_verdict "$d"

# #1390 AC-6: the app quits with a dictation still on the clipboard.
quitting() { # <want> <name> [setup]
  local d="$scratch/s5-quit" got=0
  rm -rf "$d"
  mkdir -p "$d"
  echo old > "$d/clip-before.txt"
  echo old > "$d/clip-after.txt"
  echo 0 > "$d/code.txt"
  echo 400 > "$d/took.txt"
  if [ -n "${3:-}" ]; then (cd "$d" && eval "$3"); fi
  quit_restores_clipboard_verdict "$d" > "$scratch/s5.out" 2>&1 || got=$?
  if [ "$got" = "$1" ]; then pass "$2"; else fail "$2 (status $got; it said: $(tr '\n' ' ' < "$scratch/s5.out" | head -c 300))"; fi
}
quitting 0 "#1390: the clipboard back after a quit is green"
quitting 1 "#1390: the dictation left on the clipboard after a quit is red" 'echo "Remind me." > clip-after.txt'
quitting 1 "#1390: an app that did not quit is red" 'rm code.txt'
quitting 1 "#1390: an app that crashed is red" 'echo 139 > code.txt'
quitting 1 "#1390: an unread clipboard at the quit proves nothing" ': > clip-before.txt; : > clip-after.txt'
quitting 3 "#1390: no dictation on the clipboard is not measured" 'rm took.txt'
quitting 3 "#1390: a quit as slow as the paste's own timer is not measured" 'echo 2100 > took.txt'
quitting 1 "#1390: a slow quit that left the dictation is red" 'echo 2100 > took.txt; echo x > clip-after.txt'

# #1498 AC-4: a dictation still being written when the app ends.
ending() { # <want> <name> [setup]
  local d="$scratch/s5-ending" got=0
  rm -rf "$d"
  mkdir -p "$d"
  for f in clip-before at-quit clip-after; do echo old > "$d/$f.txt"; done
  echo 0 > "$d/code.txt"
  echo "failed paste" > "$d/outcome.txt"
  : > "$d/value.txt"
  echo "failed with sound" > "$d/state.txt"
  if [ -n "${3:-}" ]; then (cd "$d" && eval "$3"); fi
  ending_pastes_nothing_verdict "$d" "Remind me." > "$scratch/s5.out" 2>&1 || got=$?
  if [ "$got" = "$1" ]; then pass "$2"; else fail "$2 (status $got; it said: $(tr '\n' ' ' < "$scratch/s5.out" | head -c 300))"; fi
}
ending 0 "#1498: nothing pasted at the end, the dictation kept as failed, is green"
ending 1 "#1498: a paste while the app ends is red" 'echo "pasted " > outcome.txt; printf "Remind me." > value.txt'
ending 1 "#1498: a copy while the app ends is red" 'echo "copied " > outcome.txt'
ending 1 "#1498: words seen on the clipboard are red" ': > seen'
ending 1 "#1498: words left on the clipboard are red" 'echo "Remind me." > clip-after.txt'
ending 1 "#1498: words in the field are red" 'printf "Remind me." > value.txt'
ending 1 "#1498: an unread field is red" 'rm value.txt'
ending 1 "#1498: an unread clipboard proves nothing" ': > clip-before.txt; : > clip-after.txt'
ending 1 "#1498: a dictation not in History is red" ': > state.txt'
ending 1 "#1498: a dictation kept without its sound is red" 'echo "failed without sound" > state.txt'
ending 1 "#1498: an app that did not quit is red" 'rm code.txt'
ending 3 "#1498: words that came before the quit are not measured" 'echo "Remind me." > at-quit.txt'
ending 3 "#1498: no quit is not measured" 'rm at-quit.txt'
ending 3 "#1498: a dictation that never reached the paste is not measured" ': > outcome.txt'
ending 3 "#1498: a dictation that failed before the paste is not measured" 'echo "failed speech" > outcome.txt'


# --- #1191: a real trackpad flick in History and on the calendar (made-up recordings) ----------
# flick_file <file> <dir 1|-1> <points a frame> <frames> [fault] [first key]: a list of rows 70 pt
# tall moving <points a frame> towards the end times <dir>, through a 600 pt viewport; the rows'
# keys count from <first key> (0). A fault is overlap, gap or against, or a 40 pt correction of the
# scroll (#1273): kept or lost, at frame 20 with the flick running or (-rest) three frames after it
# stops at frame 34. Kept, only the scroll position moves; lost, only the rows do. `lost-tall-rest`
# is a lost one of 700 pt, over the viewport's height, so no row is in both frames.
flick_file() {
  jq -n --argjson dir "$2" --argjson step "$3" --argjson n "$4" --arg fault "${5:-}" --argjson base "${6:-0}" '
    {posted: "posted 59 scroll events", wheel: 59,
     frames: [range(0; $n) as $i
       | (if $fault | endswith("-rest") then [$i, 34] | min else $i end) as $steps
       | (if $i >= (if $fault | endswith("-rest") then 37 else 20 end) then $dir * (if $fault | startswith("lost-tall") then 700 else 40 end) else 0 end) as $by
       | ($dir * $step * $steps + (if $fault | startswith("kept") then -$by else 0 end)) as $scroll
       | ($dir * $step * $steps + (if $fault | startswith("lost") then $by else 0 end)) as $s
       | ($s - ($s / 70 | floor) * 70) as $off
       | [$i * 16, $scroll, 600, -100000, 100000,
          [range(-1; 10) as $k
            | ((($s / 70 | floor) + $k + $base) | tostring) as $key
            | [("r" + $key), ($k * 70 - $off), 70]
            | if $fault == "overlap" and $k == 3 then .[1] -= 10
              elif $fault == "gap" and $k == 3 then .[1] += 10
              elif $fault == "against" and $i == 5 then .[1] += $dir * 50
              else . end
            | select(.[1] + .[2] > 0 and .[1] < 600)]]]}' > "$1"
}
flick_case() { # <cold points a frame> [fault for up] [seen keys, a JSON list]
  flick_file down.json 1 30 40
  flick_file up.json -1 30 40 "${2:-}"
  flick_file cold.json -1 "$1" 40 "" 1000
  echo "${3:-[]}" > seen.json
  flick_verdict down.json up.json cold.json seen.json
}
# flick_is <status> <words the verdict must say> <flick_case args...>: that exact status (0 green,
# 1 red, 3 not measured) and those words, so a crash or a skip never passes for red.
flick_is() {
  local want=$1 words=$2 got=0
  shift 2
  flick_case "$@" > flick.out || got=$?
  [ "$got" -eq "$want" ] && grep -q "$words" flick.out
}
expect 0 "#1191: flicks that move with the scroll, rows whole, cold as far as warm, are green" flick_is 0 "cold for" 30
expect 0 "#1191: a cold flick at 90% of the warm one is green" flick_is 0 "cold for" 27
expect 0 "#1191: a cold flick cut to 80% of the warm one is red" flick_is 1 "cut the momentum short" 24
expect 0 "#1191: rows overlapping in a frame are red" flick_is 1 "overlap r" 30 overlap
expect 0 "#1191: a blank between rows is red" flick_is 1 "gap r" 30 gap
expect 0 "#1191: the row in view moving against the flick is red" flick_is 1 "against the flick" 30 against
expect 0 "#1273: a correction of the scroll once the flick stops is green" flick_is 0 "cold for" 30 kept-rest
expect 0 "#1273: a correction of the scroll near the top, with the flick running, is green" flick_is 0 "cold for" 30 kept
expect 0 "#1273: a correction lost once the flick stops is red" flick_is 1 "moved -40 pt where the list scrolled 0 at frame 37: a correction of the scroll was lost" 30 lost-rest
expect 0 "#1273: a correction lost with the flick running is red" flick_is 1 "moved -70 pt where the list scrolled -30 at frame 20: a correction of the scroll was lost" 30 lost
expect 0 "#1273: a lost correction taller than the viewport is red" flick_is 1 "no row in view at frame 36 was still there at frame 37, where the list scrolled 0 pt" 30 lost-tall-rest
expect 0 "#1191: a cold flick over rows drawn before is not measured" flick_is 3 "it was not cold" 30 "" '["r990","r991","r992","r993","r994","r995","r996","r997","r998","r999","r980","r981","r982"]'
# Rows drawn before only where the momentum ends (the last fifth of the travel): still measured.
expect 0 "#1191: a cold flick that ends over rows drawn before is measured" flick_is 0 "cold for" 30 "" '["r985","r984"]'
flick_not_measured() { flick_case 30 > /dev/null; flick_file up.json -1 1 40; flick_verdict down.json up.json cold.json seen.json > /dev/null; [ $? -eq 3 ]; }
expect 0 "#1191: a flick that did not land is not measured" flick_not_measured
flick_missing() { flick_verdict down.json nothing.json cold.json seen.json > /dev/null; [ $? -eq 3 ]; }
expect 0 "#1191: a recording not kept is not measured" flick_missing
flick_no_seen() { flick_verdict down.json up.json cold.json none.json > /dev/null; [ $? -eq 3 ]; }
expect 0 "#1191: no list of the rows drawn before is not measured" flick_no_seen
# Live run 51235965717: the page's error was kept as that list, and its strings are no rows.
flick_seen_error() { flick_case 30 "" '{"error": "javascript error", "message": "undefined is not an object"}' > flick.out; [ $? -eq 3 ] && grep -q "no list of the rows drawn before" flick.out; }
expect 0 "#1191: an error in place of the rows drawn before is not measured" flick_seen_error
# Three readable recordings, but the cold one's scroll position is no number: how cold the flick
# was cannot be worked out. Red, never green without it (review of ebee3e8).
flick_cold_fails() {
  flick_case 30 > /dev/null
  jq '.frames[0][1] = "x"' cold.json > broken.json
  flick_verdict down.json up.json broken.json seen.json > flick.out
  [ $? -eq 1 ] && grep -q "how cold the cold flick was could not be worked out" flick.out
}
expect 0 "#1191: a cold flick whose coldness cannot be worked out is red" flick_cold_fails
# top_file [fault]: a flick up from 1,200 pt, 60 pt a frame, to a list that starts 90 pt down the
# page (a day heading of 40 pt, then rows of 70), and 60 frames at rest there.
top_file() {
  jq -nc --arg fault "${1:-}" '{posted: "p", wheel: 9, frames: [range(0; 80) as $i
    | ([1200 - 60 * $i, (if $fault == "short" then 300 else 0 end)] | max) as $s
    | (if $fault == "band" and $i >= 21 and $i < 26 then -20 else $s end) as $s
    | (90 - $s + (if $fault == "lost" and $i >= 20 then -30 else 0 end) + (if $fault == "moving" and $i == 70 then 5 else 0 end)
        + (if $fault == "against" and $i == 5 then -200 else 0 end)) as $t
    | [$i * 17, $s, 600, (90 - $s), 3000,
       [(["dToday", $t, 40], (range(0; 40) as $k | ["r\(900 - $k)", ($t + 40 + 70 * $k + (if ($fault == "blank" and $k == 3) or ($fault == "gap" and $i == 12 and $k == 12) then 9 else 0 end)), 70]))
        | select(.[1] + .[2] > 0 and .[1] < 600)]]]}' > top.json
}
top_is() { # <status> <words> [fault]
  local got=0
  top_file "${3:-}"
  flick_top_verdict top.json r900 > top.out || got=$?
  [ "$got" -eq "$1" ] && grep -q "$2" top.out
}
expect 0 "#1273: a flick that ends at the list's start, still, is green" top_is 0 "frames to the top"
expect 0 "#1273: the rubber band at the top is not judged" top_is 0 "frames to the top" band
expect 0 "#1273: a flick whose momentum ends short of the top is red" top_is 1 "stopped 300 pt short of the top" short
expect 0 "#1273: a list whose start is out of its place at the end is red" top_is 1 "does not begin with its first day at its own top" lost
expect 0 "#1273: a list still moving at the end is red" top_is 1 "still moving in its last 500 ms" moving
expect 0 "#1273: a row that moves against the flick on the way to the top is red" top_is 1 "against the flick" against
expect 0 "#1273: a blank at the end is red" top_is 1 "rows overlapping or a blank at the end" blank
expect 0 "#1273: a blank on the way to the top is red" top_is 1 "1 frames with rows overlapping or a blank, first at frame 12" gap
top_changed() { # <words> <jq change>: that recording is red with those words
  local got=0
  top_file; jq -c "$2" top.json > top2.json
  flick_top_verdict top2.json r900 > top.out || got=$?
  [ "$got" -eq 1 ] && grep -q "$1" top.out
}
expect 0 "#1273: a list that ends without its newest row is red" top_changed "and r900 under it" '.frames[][5] |= map(if .[0] == "r900" then .[0] = "r42" else . end)'
expect 0 "#1273: a list that ends without its first day is red" top_changed "first day at its own top" '.frames[][5] |= map(if .[0] == "dToday" then .[0] = "rToday" else . end)'
expect 0 "#1273: a recording too short to show the list at rest is red" top_changed "still moving in its last" '.frames |= .[:25]'
top_small() { top_file; jq -c '.frames = [range(0; 30) as $i | .frames[0]]' top.json > top2.json; flick_top_verdict top2.json r900 > top.out; [ $? -eq 3 ] && grep -q "^top: 30 frames" top.out; }
expect 0 "#1273: a flick that moved under 200 pt is not measured" top_small
# The finger must leave the list above where it folds (about 700 pt), and the momentum (0.8 of the
# finger's points in Gesture.swift) must be enough for the rest.
top_flick_fits() { # <rig-live.sh>
  local start points
  start=$(sed -n '/history_shown; then$/,/flick_top/s/.*flick_scroll_to \([0-9]*\)$/\1/p' "$1" | tail -1)
  # shellcheck disable=SC2016 # the script's own words, written as is
  points=$(sed -n 's/.*main -\([0-9]*\) "$flick_top".*/\1/p' "$1")
  [ $((start - points)) -ge 850 ] && [ $((points * 18 / 10)) -ge $((start + 300)) ]
}
expect 0 "#1273: the flick to the top gets there by its momentum" top_flick_fits "$root/scripts/rig-live.sh"
# shellcheck disable=SC2016 # the script's own words, written as is
sed 's/main -2000 "$flick_top"/main -3000 "$flick_top"/' "$root/scripts/rig-live.sh" > "$scratch/top-long.sh"
expect 1 "#1273: a finger that reaches the top by itself is caught" top_flick_fits "$scratch/top-long.sh"
top_none() { flick_top_verdict nothing.json r900 > /dev/null; [ $? -eq 3 ]; }
expect 0 "#1273: a flick to the top not recorded is not measured" top_none
top_unmoved() { top_file; jq -c '.frames |= .[25:]' top.json > top2.json; flick_top_verdict top2.json r900 > /dev/null; [ $? -eq 3 ]; }
expect 0 "#1273: a flick that never left the top is not measured" top_unmoved
# macOS's bash 3.2 expands braces with a comma inside a quoted "$(...)", so that run's page got two
# broken scripts for one and the list never grew. The real line, its page a stand-in; and, as the
# bash of CI's Linux does not do that, no such braces in the source either.
history_long_whole() {
  sed -n '/^history_long_js=/,/46000"$/p; /^history_long()/,/}$/p' "$here/scripts/rig-live.sh" > long.sh
  # shellcheck disable=SC2016 # expanded by the bash that runs it
  /bin/bash -c 'js() { printf "%s\n--\n" "$2" >> long.txt; echo true; }; . ./long.sh; rm -f long.txt; history_long' 2> /dev/null &&
    [ "$(grep -c '^--$' long.txt)" -eq 1 ] && grep -qF '{ids: [], stops: []}' long.txt
}
expect 0 "#1191: the page gets History's load script whole" history_long_whole
quoted_js_braces() { perl -0ne 'while (/"\$\(js (.*?)\)"/sg) { my $js = $1; print "$js\n" if $js =~ /\{[^{}]*,[^{}]*\}/ }' "$@"; }
no_quoted_js_braces() { [ -z "$(quoted_js_braces "$here"/scripts/rig-live.sh "$here"/scripts/rig-live-lib.sh "$here"/scripts/rig-e2e-lib.sh)" ]; }
expect 0 "#1191: no script to the page has braces that bash 3.2 expands" no_quoted_js_braces
# cal_file <file> <tops...>: the window's top in hours, one a frame, start the floor of each.
cal_file() {
  local f=$1
  shift
  printf '%s\n' "$@" | jq -s '{posted: "posted 59 scroll events", frames: [to_entries[] | [.key * 16, (.value | floor), .value]]}' > "$f"
}
cal_status() { cal_file cal.json "$@"; calendar_flick_verdict cal.json > /dev/null; echo $?; }
cal_is() { [ "$(cal_status "${@:2}")" = "$1" ]; }
expect 0 "#1191: a calendar flick that moves by the point and settles on 9 is green" cal_is 0 8 8 8.2 8.5 8.8 9.1 9.3 9.2 9 9
expect 0 "#1191: a calendar flick that moves only in whole hours is red" cal_is 1 8 8 9 9 10 10 10
expect 0 "#1191: a jump of an hour between frames is red" cal_is 1 8 8.2 8.3 9.3 9.4 9.2 9
expect 0 "#1191: a window left between hours is red" cal_is 1 8 8.2 8.4 8.5 8.6 8.6
expect 0 "#1191: a calendar flick that did not move is not measured" cal_is 3 8 8 8 8 8 8
cal_missing() { calendar_flick_verdict none.json > /dev/null; [ $? -eq 3 ]; }
expect 0 "#1191: a calendar recording not kept is not measured" cal_missing
# Live run 50929024859: macOS awk (20200816) reads `\x27` greedily, so `\x27en` became `~n` and
# the seed's SQL broke: 0 rows, and both flick checks not measured on both passes. The seed is
# run as run 2f runs it, with the system's awk (/usr/bin/awk, the runner's) and sqlite3.
seeded() { # <sql query>: its answer on a store seeded by history_seed_sql
  rm -f seed.sqlite3
  # shellcheck disable=SC2030,SC2031 # each test sets its own, in a shell of its own
  (PATH="/usr/bin:$PATH" history_seed_sql 1766400000000) | sqlite3 seed.sqlite3 > /dev/null 2>&1
  sqlite3 seed.sqlite3 "$1" 2> /dev/null
}
seed_rows() {
  [ "$(seeded "SELECT count(*), sum(language = 'en'), sum(state = 'done'), sum(text LIKE '%.'), sum(app = 'Notes') FROM dictations")" = "1000|1000|1000|1000|1000" ]
}
expect 0 "#1191: run 2f's seed makes 1,000 dictations in English, done, each ending in a full stop" seed_rows
# Every awk of the live job takes its quote as a variable (awk -v q="'"): no `\x27` escape at all,
# so a Linux awk that reads it well cannot hide the fault from this test.
no_hex_quote() { ! grep -n '\\x27' "$root/scripts/rig-live.sh" "$root/scripts/rig-live-lib.sh"; }
expect 0 "#1191: no awk of the live job writes a quote as \\x27 (macOS awk misreads it)" no_hex_quote
# The coordinator's rule for #1191: a flick check not measured is never green.
printf 'live::history_flick_keeps_place\nlive::calendar_flick_settles\n' > "$scratch/checks-flick.txt"
flick_skips() { # <report lines...>
  tap="$scratch/fs.tap"
  echo "# live" > "$tap"
  for l in "$@"; do echo "$l" >> "$tap"; done
  failures=0
  live_verdict "$scratch/checks-flick.txt" > /dev/null
}
expect 0 "#1191: both flick checks ok is green" flick_skips "ok history_flick_keeps_place" "ok calendar_flick_settles"
expect 1 "#1191: History's flick not measured is red" flick_skips "ok history_flick_keeps_place # SKIP not measured: no recording" "ok calendar_flick_settles"
expect 1 "#1191: the calendar's flick not measured is red" flick_skips "ok history_flick_keeps_place" "ok calendar_flick_settles # SKIP not measured: no recording"

expect 0 "922 AC-18: the turn cancelled and no request after the Escape is green" agent_esc_verdict "4 1 failed:Cancelled" 3 3
expect 1 "922 AC-18: a request after the Escape is red" agent_esc_verdict "4 1 failed:Cancelled" 3 4
expect 1 "922 AC-18: an answer after the Escape is red" agent_esc_verdict "4 1 answered:" 3 3
expect 1 "922 AC-18: a count not read is red" agent_esc_verdict "4 1 failed:Cancelled" "" ""
printf 'see the dentist' > "$scratch/words.txt"
printf 'You saw the dentist in September.' > "$scratch/words-answer.txt"
words_are() { agent_words_verdict "$scratch/$1" "see the dentist" "$2" 3 "$3" mine "$4"; }
expect 0 "922 AC-18a: the words in the field, the turn cancelled and the clipboard back is green" words_are words.txt "4 1 failed:Cancelled" 3 mine
expect 1 "922 AC-18a: the answer in the field is red" words_are words-answer.txt "4 1 failed:Cancelled" 3 mine
expect 1 "922 AC-18a: a field not read is red" words_are none.txt "4 1 failed:Cancelled" 3 mine
expect 1 "922 AC-18a: a request after the click is red" words_are words.txt "4 1 failed:Cancelled" 4 mine
expect 1 "922 AC-18a: an answer after the click is red" words_are words.txt "4 1 answered:" 3 mine
expect 1 "922 AC-18a: a clipboard not put back is red" words_are words.txt "4 1 failed:Cancelled" 3 "see the dentist"
expect 1 "922 AC-18a: no words read from the card is red" agent_words_verdict "$scratch/none.txt" "" "4 1 failed:Cancelled" 3 3 mine mine
placed_are() { agent_words_placed_verdict "$scratch/$1" "see the dentist" "$2" "$3" "$4"; }
copied_card="see the dentist Stopped Open in Chat Copied, not pasted: password field"
expect 0 "922 AC-18a: the words from a whole answer, and copied for a password field, is green" placed_are words.txt "$copied_card" 0 "see the dentist"
expect 1 "922 AC-18a: the answer pasted from a whole answer is red" placed_are words-answer.txt "$copied_card" 0 "see the dentist"
expect 1 "922 AC-18a: a card that does not say they were copied is red" placed_are words.txt "" 0 "see the dentist"
expect 1 "922 AC-18a: words in a password field are red" placed_are words.txt "$copied_card" 15 "see the dentist"
expect 1 "922 AC-18a: a password field not read is red" placed_are words.txt "$copied_card" "" "see the dentist"
expect 1 "922 AC-18a: words not copied are red" placed_are words.txt "$copied_card" 0 mine
expect 0 "922 R-33: an answer after a key that leaves Return to the app is green" agent_answered_verdict "click 1"
expect 1 "922 R-33: an answer after a key with its keys is red" agent_answered_verdict "held 0"
expect 1 "922 R-33: an answer after a key that leaves Return to nobody is red" agent_answered_verdict "click 0"
expect 1 "922 R-33: an answer after a key never seen is red" agent_answered_verdict ""
expect 0 "922 AC-24: a Return for the app after a key, and for the card after none, is green" agent_typing_verdict "click 0 1 0" "click 1 1 0" "held 0 0 1" "click 0 1 0" "held 0 0 1"
expect 1 "922 AC-24: a card with its keys after a key is red" agent_typing_verdict "held 0 0 1" "click 1 1 0" "held 0 0 1" "click 0 1 0" "held 0 0 1"
expect 1 "922 AC-24: a Return while the agent works, wrong card, is red" agent_typing_verdict "click 0 1 0" "held 1 0 1" "held 0 0 1" "click 0 1 0" "held 0 0 1"
expect 1 "922 R-33: a Return that did not reach the app is red" agent_typing_verdict "click 0 1 0" "click 0 1 0" "held 0 0 1" "click 0 1 0" "held 0 0 1"
expect 1 "922 AC-24: a card that never takes Return is red" agent_typing_verdict "click 0 1 0" "click 1 1 0" "click 0 1 0" "click 0 1 0" "held 0 0 1"
expect 1 "922 AC-24: a card never seen is red" agent_typing_verdict "" "" "" "" ""
expect 1 "922 R-33: the case in Home with any other result is red" agent_typing_verdict "click 0 1 0" "click 1 1 0" "held 0 0 1" "held 0 0 1" "held 0 0 1"
expect 1 "922 R-33: the cases in Home never run are red" agent_typing_verdict "click 0 1 0" "click 1 1 0" "held 0 0 1"
expect 1 "922 R-33: a card that never has its keys again after Home is red" agent_typing_verdict "click 0 1 0" "click 1 1 0" "held 0 0 1" "click 0 1 0" "click 0 1 0"
expect 0 "922 AC-24: an early Return is the app's, a click adds the event, a later Return adds another card's" agent_event_verdict "280 click 1 0" 1 "1240 added 0 1" "0 0 1 1 1 1"
expect 1 "922 AC-24: an early Return that confirms is red" agent_event_verdict "280 added 0 1" 1 "1240 added 0 1" "0 0 1 1 1 1"
expect 1 "922 AC-24: a later Return that does nothing is red" agent_event_verdict "280 click 1 0" 1 "1240 other 0 0" "0 0 1 1 0 0"
expect 1 "922 AC-24: a later Return that goes to the app is red" agent_event_verdict "280 click 1 0" 1 "1240 click 1 0" "0 0 1 1 0 0"
expect 1 "922 AC-24: an early Return that nobody got is red" agent_event_verdict "280 click 0 0" 1 "1240 added 0 1" "0 0 1 1 1 1"
expect 1 "922 AC-24: an early Return that the app got twice is red" agent_event_verdict "280 click 2 0" 1 "1240 added 0 1" "0 0 1 1 1 1"
expect 1 "922 AC-24: an event added before the click is red" agent_event_verdict "280 click 1 0" 1 "1240 added 0 1" "1 1 1 1 1 1"
expect 1 "922 AC-24: another event than the card's is red" agent_event_verdict "280 click 1 0" 1 "1240 added 0 1" "0 0 1 0 1 1"
expect 1 "922 AC-24: another event than the later card's is red" agent_event_verdict "280 click 1 0" 1 "1240 added 0 1" "0 0 1 1 1 0"
expect 1 "922 AC-24: an event added twice is red" agent_event_verdict "280 click 1 0" 2 "1240 added 0 1" "0 0 2 2 1 1"
expect 1 "922 AC-24: an early Return sent too late is not green" agent_event_verdict "430 added 0 1" 1 "1240 added 0 1" "0 0 1 1 1 1"
expect 1 "922 AC-24: an event's card never seen is not green" agent_event_verdict "" "" "" ""
late_status=0
(setup && agent_event_verdict "430 added 0 1" 1 "1240 added 0 1" "0 0 1 1 1 1") > /dev/null 2>&1 || late_status=$?
if [ "$late_status" = 3 ]; then
  pass "922 AC-24: an early Return sent too late is not measured"
else
  fail "922 AC-24: an early Return sent too late is not measured (status $late_status)"
fi

# rig-live.sh writes no bare `ok`: every listed check comes from report_check with its own
# verdict (the one this file tests for it), once. A listed check missing here is refused too.
verdict_for() {
  case "$1" in
    virtual_input) echo input_verdict ;;
    dictations_traced) echo traced_verdict ;;
    focus_stays) echo focus_verdict ;;
    paste_lands) echo paste_verdict ;;
    secure_field_is_silent) echo secure_verdict ;;
    native_look) echo look_verdict ;;
    panel_look) echo look_verdict ;;
    panel_draft_follows_hyper) echo draft_follows_verdict ;;
    panel_open_ms) echo panel_open_verdict ;;
    agent_card_keeps_focus) echo focus_verdict ;;
    agent_esc_cancels) echo agent_esc_verdict ;;
    agent_words_pasted) echo agent_words_verdict ;;
    agent_words_placed) echo agent_words_placed_verdict ;;
    agent_answer_after_typing) echo agent_answered_verdict ;;
    agent_card_after_typing) echo agent_typing_verdict ;;
    agent_event_takes_return) echo agent_event_verdict ;;
    bubble_countdown) echo bubble_countdown_verdict ;;
    black_pill_*) echo "black_pill_verdict ${1#black_pill_}" ;;
    soak) echo soak_verdict ;;
    idle) echo idle_verdict ;;
    budgets) echo budgets_verdict ;;
    dock_click_keeps_home) echo dock_verdict ;;
    panel_follows_drag) echo drag_full_verdict ;;
    panel_follows_reset_position) echo reset_verdict ;;
    panel_idle_waits_for_the_pointer) echo idle_pointer_verdict ;;
    panel_resizes_from_the_grip) echo grip_verdict ;;
    panel_hops_when_unusable) echo hop_verdict ;;
    panel_fades_out) echo fade_verdict ;;
    panel_tab_click) echo tab_click_verdict ;;
    panel_paste_again) echo paste_again_verdict ;;
    panel_double_click_opens_history) echo double_click_verdict ;;
    click_at_start_lets_go) echo start_click_verdict ;;
    panel_mail_row_hover) echo hover_verdict ;;
    panel_menu_keys) echo menu_keys_verdict ;;
    home_on_screen) echo home_on_screen_verdict ;;
    command_key_warms_the_commands_host) echo warm_verdict ;;
    a_real_key_press_is_timed) echo press_wait_verdict ;;
    shift_return_includes_the_selected_text) echo include_key_verdict ;;
    closing_keys_lose_no_click) echo key_filter_verdict ;;
    call_is_noticed) echo call_noticed_verdict ;;
    call_sense_at_rest) echo call_rest_verdict ;;
    panel_focus_stays) echo panel_focus_stays_verdict ;;
    panel_keys_release) echo panel_keys_release_verdict ;;
    first_key_goes_to_the_app) echo first_key_verdict ;;
    meeting_card_takes_no_stray_return) echo meeting_return_verdict ;;
    early_enter_goes_to_the_app) echo early_enter_verdict ;;
    early_number_goes_to_the_app) echo early_number_verdict ;;
    nothing_recorded_before_yes) echo nothing_before_yes_verdict ;;
    each_side_in_its_own_file) echo own_file_verdict ;;
    dictation_inside_a_meeting) echo dictation_inside_verdict ;;
    stops_after_hang_up) echo after_hang_up_verdict ;;
    killed_while_recording) echo killed_recording_verdict ;;
    lost_sound_comes_back) echo lost_sound_verdict ;;
    recording_sign_is_always_there) echo recording_sign_verdict ;;
    enter_after_a_dictation_goes_to_the_app) echo enter_after_dictation_verdict ;;
    digits_reach_the_app) echo later_digits_verdict ;;
    click_on_a_choice_puts_off) echo later_pick_verdict ;;
    click_elsewhere_closes_the_choices) echo later_elsewhere_verdict ;;
    pointer_holds_the_done_card) echo done_card_held_verdict ;;
    undo_key_after_a_dictation_goes_to_the_app) echo undo_after_dictation_verdict ;;
    panel_remind_keys) echo panel_remind_keys_verdict ;;
    panel_ask_box_cursor) echo panel_ask_box_cursor_verdict ;;
    panel_esc_gives_the_keyboard_back) echo panel_esc_back_verdict ;;
    panel_shortcut_is_held) echo panel_shortcut_held_verdict ;;
    panel_click_outside) echo panel_click_outside_verdict ;;
    panel_click_outside_every_way) echo panel_outside_ways_verdict ;;
    panel_closes_and_opens_again) echo panel_again_verdict ;;
    panel_dictation_pastes) echo panel_dictation_pastes_verdict ;;
    panel_dictation_pastes_while_busy) echo panel_busy_paste_verdict ;;
    panel_key_holds_the_paste) echo panel_key_holds_paste_verdict ;;
    busy_app_gets_the_dictation) echo busy_app_paste_verdict ;;
    a_copy_after_a_dictation_is_kept) echo copy_kept_verdict ;;
    quitting_puts_the_clipboard_back) echo quit_restores_clipboard_verdict ;;
    ask_card_keys) echo ask_keys_verdict ;;
    deep_draft_esc_* | deep_ask_esc_* | deep_ask_during_a_dictation_leaves_its_esc) echo real_esc_verdict ;;
    deep_folder_panel | deep_start_enter_after_a_project) echo deep_live_verdict ;;
    dictation_during_a_check) echo deep_dictation_verdict ;;
    ending_pastes_nothing) echo ending_pastes_nothing_verdict ;;
    history_flick_keeps_place) echo flick_verdict ;;
    history_flick_reaches_top) echo flick_top_verdict ;;
    calendar_flick_settles) echo calendar_flick_verdict ;;
    *) return 1 ;;
  esac
}
wiring() { # <script> <checks list>
  if grep -nE '(^|[;&|]|then|else|do)[[:space:]]*ok[[:space:]]' "$1"; then return 1; fi
  sed -n 's/^live::\([a-z_]*\)$/\1/p' "$2" | while read -r c; do
    v=$(verdict_for "$c") || { echo "$c has no verdict in this test"; exit 1; }
    [ "$(grep -cE "^[[:space:]]*report_check $c $v( |$)" "$1")" -eq 1 ] || { echo "$c is not reported once through $v"; exit 1; }
  done
}
expect 0 "AC-29: rig-live.sh reports every listed check through its own verdict, once, and no bare ok" wiring "$here/scripts/rig-live.sh" "$here/rig/live-checks.txt"
left_out_skips() { tap="$scratch/lo.tap"; : > "$tap"; failures=0; report_left_out soak > /dev/null; [ "$(cat "$tap")" = "ok soak # SKIP not measured: not run on the retry (design 9)" ] && [ "$failures" -eq 0 ]; }
expect 0 "design 9: a check the retry leaves out is a skip, never ok" left_out_skips
# shellcheck disable=SC2016 # written as is
retry_branch() { [ "$RETRY_LEAVES_OUT" = "soak idle budgets" ] && grep -qx '  for t in $RETRY_LEAVES_OUT; do report_left_out "$t"; done' "$here/scripts/rig-live.sh"; }
expect 0 "design 9: the retry reports the soak, idle and budgets through report_left_out" retry_branch
printf '# live\nnot ok soak\n' > "$scratch/soak1.tap"; printf '# live\n' > "$scratch/soak2.tap"
( tap="$scratch/soak2.tap"; report_left_out soak > /dev/null )
printf 'live::soak\n' > "$scratch/soak-checks.txt"
soak_stays_red() { merge_reports "$scratch/soak-checks.txt" "$scratch/soak1.tap" "$scratch/soak2.tap" > "$scratch/soakm.tap"; grep -qx "not ok soak" "$scratch/soakm.tap" && tap="$scratch/soakm.tap" && ! live_verdict "$scratch/soak-checks.txt" "" > /dev/null 2>&1; }
expect 0 "AC-8b-1: a red soak keeps its first line after the retry, which leaves it out (review 2 of PR 962)" soak_stays_red
printf 'x\nif true; then ok paste_lands; fi\n' > "$scratch/bare.sh"
printf 'live::paste_lands\n' > "$scratch/one.txt"
expect 1 "AC-29: a bare ok is refused" wiring "$scratch/bare.sh" "$scratch/one.txt"
printf 'report_check paste_lands traced_verdict x\n' > "$scratch/other.sh"
expect 1 "AC-29: a check reported through another check's verdict is refused" wiring "$scratch/other.sh" "$scratch/one.txt"
printf 'report_check other paste_verdict\n' > "$scratch/none.sh"
expect 1 "AC-29: a listed check with no report_check is refused" wiring "$scratch/none.sh" "$scratch/one.txt"

# --- #1233 AC-3: the countdown in Hyper's pill --------------------------------------------------
# count_is <window width or -> <reading…>: a second a reading; `-` as a reading is none.
count_is() {
  local t=0 width=$1 r
  shift
  : > "$scratch/count.tsv"
  for r in "$@"; do
    t=$((t + 1000))
    [ "$r" = - ] && r=""
    [ "$r" = wide ] && { width=99; r=""; }
    printf '%s\t%s\t96\t%s\n' "$t" "$width" "$r" >> "$scratch/count.tsv"
  done
  bubble_countdown_verdict "$scratch/count.tsv" glass
}
expect 0 "#1233: four falling seconds in one window, then none, are green" count_is 96 - 0:10 0:10 0:07 0:03 "X 0:01" - -
expect 1 "#1233: three seconds read are red" count_is 96 0:10 0:07 0:03 - -
expect 1 "#1233: a countdown that goes up is red" count_is 96 0:10 0:07 0:08 0:03 0:01 - -
expect 1 "#1233: a window that changes size is red" count_is 96 0:10 0:07 0:05 0:03 wide - -
expect 1 "#1233: a countdown there to the end is red" count_is 96 0:10 0:07 0:03 0:01
expect 1 "#1233: a second that stays, then goes, is red" count_is 96 0:10 0:07 0:03 0:01 0:01 0:01 0:01 0:01 - -
status_is 3 "#1233: no capture at all is not measured" count_is 96
# Spec 1364 AC-4: the black pill's window, 120 by 32, is there only while it records: `-` is a moment
# without it.
black_count() { # <look> <reading…>
  local t=0 look=$1 r
  shift
  : > "$scratch/count.tsv"
  for r in "$@"; do
    t=$((t + 1000))
    if [ "$r" = - ]; then printf '%s\t-\t-\t\n' "$t"; else printf '%s\t120\t32\t%s\n' "$t" "$r"; fi >> "$scratch/count.tsv"
  done
  bubble_countdown_verdict "$scratch/count.tsv" "$look"
}
status_is 0 "1364 AC-4: the pill counts down and its window goes" black_count black - - "" 0:10 0:07 0:03 0:01 - -
status_is 1 "1364 AC-4: a pill that keeps its digits to the end is red" black_count black - 0:10 0:07 0:03 0:01
status_is 1 "1364 AC-4: the black pill's window with the glass look is red" black_count glass "" 0:10 0:07 0:03 0:01 "" ""
status_is 3 "1364 AC-4: a pill never there is not measured" black_count black - - -
status_is 3 "1364 AC-4: no look said is not measured" black_count "" 0:10 0:07 0:03 0:01 - -
glass_as_black() { count_is 96 - 0:10 0:07 0:03 0:01 - - > /dev/null; bubble_countdown_verdict "$scratch/count.tsv" black; }
status_is 1 "1364 AC-4: Hyper's own window with the black look is red" glass_as_black

# --- Spec 1364: the black dictation pill --------------------------------------------------------
quick='60\t77\thyperme\t25\t1\t488\t100\t420\t520\tQuick panel'
# One window list: Hyper at 464,569 (cell 96), over the fixture; before him the pill, when asked.
bp="$scratch/bp"
pill_list() { # <file> <pill's x or -> <its width> [more rows, in front]
  mkdir -p "$(dirname "$bp/$1")"
  {
    case "${4:-}" in "") ;; quick) printf '%b\n' "$quick" ;; *) printf '%b\n' "$4" ;; esac
    [ "$2" = - ] || printf '51\t77\thyperme\t25\t1\t%s\t601\t%s\t32\tDictation pill\n' "$2" "$3"
    printf '41\t77\thyperme\t25\t1\t%s\t569\t96\t96\t\n' "${hyper_x:-464}"
    printf '9\t99\tfixture\t0\t1\t%s\tRig live fixture\n' "${fixture_at:-212\t480\t600\t228}" | sed 's/\\t/	/g'
  } > "$bp/$1"
}
pill_state() { mkdir -p "$(dirname "$bp/$1")"; echo "state x active=${3:-1} key=1 front=99 responder=text sel=$2 text=${4:-40} secure=0" > "$bp/$1.state"; }
put() { mkdir -p "$(dirname "$bp/$1")"; printf '%s' "$2" > "$bp/$1"; }
black() { local step=$1; shift; black_pill_verdict "$step" black 77 "$bp" "$@"; }
changed() { # <maker of a good folder> <change, in that folder> <verdict...>
  rm -rf "$bp"
  "$1"
  (cd "$bp" && eval "$2")
  shift 2
  "$@"
}
look_said() { printf 'x\nHyperMe: dictation look: %s\n' "$1" > "$scratch/app.out"; [ "$(dictation_look "$scratch/app.out")" = "$2" ]; }
expect 0 "1364: the look the app says is read" look_said black black
expect 0 "1364: the glass look too" look_said glass glass
expect 1 "1364: a word that is no look is not one" look_said blue blue
rm -rf "$bp"
window_of() { [ "$("$1" "$bp/$2" 77)" = "$3" ]; }
pill_list one.tsv 452 120
expect 0 "1364: the pill's window is found by its name" window_of dictation_window one.tsv 51
expect 1 "1364: another app's is not" dictation_window "$bp/one.tsv" 99
expect 1 "1364, AC-31: the pill is never the panel to capture" panel_window "$bp/one.tsv" 77
pill_list both.tsv 452 120 '39\t77\thyperme\t25\t1\t332\t400\t360\t106\tTauri App'
expect 0 "1364, AC-31: with the pill there the pill's panel is still found" window_of panel_window both.tsv 39
at_is() { [ "$(pill_point "$bp/one.tsv" 77 "$1")" = "$2" ]; }
expect 0 "1364: the held pill's outer point is outside the cell" at_is outer "458 617"
expect 1 "1364: a held pill has no ✕" pill_point "$bp/one.tsv" 77 cancel
pill_list one.tsv 442 140
expect 0 "1364: ✕'s point" at_is cancel "454 617"
expect 0 "1364: ✓'s point" at_is finish "570 617"
expect 0 "1364: the middle" at_is middle "512 617"
hyper_x=484 pill_list one.tsv 442 140
expect 1 "1364: a ✓ inside the cell is no point" pill_point "$bp/one.tsv" 77 finish

rows_are() { [ "$(rows_beside_pill "$bp/$1" 77)" = "$2" ]; }
pill_list one.tsv 452 120
expect 0 "1364 AC-2: the pill's rows in Hyper's window" rows_are one.tsv "96 32 64"
pill_list none.tsv - 0
expect 1 "1364 AC-2: no pill has no rows" rows_beside_pill "$bp/none.tsv" 77

good_held() {
  pill_list before.tsv - 0
  pill_list held.tsv 452 120
  pill_list after.tsv - 0
  put hyper-held.txt 1
  put hyper-after.txt 90
}
status_is 0 "1364 AC-2: one pill over Hyper, then Hyper alone" changed good_held : black held
# Run 52764586838, focus/held.tsv: the pill came up between the window server's two answers and was
# printed last, after the wallpaper, as if on screen behind Hyper. Such a window is `?` now, after the
# others: not on screen, not gone, in no order. <file> <name>: that window of a good list, so.
came_or_went() { awk -F'\t' -v OFS='\t' -v n="$2" '$2 == 77 && $10 == n { $5 = "?"; late = late $0 "\n"; next } { print } END { printf "%s", late }' "$bp/$1" > "$bp/s" && mv "$bp/s" "$bp/$1"; }
says_is() { # <what it says> <cmd...>
  local want=$1 said
  shift
  said=$("$@")
  case "$said" in *"$want"*) ;; *) echo "$said"; return 1 ;; esac
}
status_is 1 "#1364: a pill that came as the list was read is red, not in order" changed good_held 'came_or_went held.tsv "Dictation pill"' black held
expect 0 "#1364: and is not called behind Hyper" says_is "0 dictation pills on screen" changed good_held 'came_or_went held.tsv "Dictation pill"' black held
status_is 1 "#1364: one that is going is not gone" changed good_held 'cp held.tsv after.tsv; came_or_went after.tsv "Dictation pill"' black held
status_is 1 "#1364: a Hyper that came or went has no order either" changed good_held 'came_or_went held.tsv ""' black held
status_is 1 "#1364: a second pill that came or went is red" changed good_held 'cp held.tsv t; came_or_went t "Dictation pill"; tail -1 t >> held.tsv; rm t' black held
# What rig-live.sh itself writes and answers from such a list, by its own lines.
live_line() { grep "^$1() {.*}\$" "$root/scripts/rig-live.sh"; }
pill_list on.tsv 452 120 quick
pill_list off.tsv - 0
cp "$bp/on.tsv" "$bp/untold.tsv"
came_or_went untold.tsv "Dictation pill"
came_or_went untold.tsv "Quick panel"
cp "$bp"/{on,off,untold}.tsv "$scratch"
: > "$scratch/unread.tsv"
# shellcheck disable=SC2016,SC2329 # the script's own text; what it calls
moments_are() ( # <the sizes run 2d keeps> <list…>: its loop, over those lists
  want=$1
  shift
  lists=("$@") countdown="$scratch/moments" look=black dictation_drawn=dictation_window pid=77 i=0 shots=() ends=$#
  rm -rf "$countdown"
  mkdir -p "$countdown"
  : > "$countdown/captures.tsv"
  echo 0 > "$countdown/turn"
  now_ms() { cat "$countdown/turn"; }
  rw() { local t; t=$(now_ms); echo $((t + 1)) > "$countdown/turn"; cat "$scratch/${lists[$t]}.tsv"; }
  screencapture() { :; }
  sleep() { :; }
  loop=$(sed -n '/^  while \[ "\$(now_ms)" -lt "\$ends" \]; do$/,/^  done$/p' "$root/scripts/rig-live.sh")
  [ -n "$loop" ] || { echo "no loop of run 2d"; return 1; }
  eval "$loop"
  kept=$(cut -f2 "$countdown/captures.tsv" | tr '\n' ' ')
  [ "$kept" = "$want" ] || { echo "kept: $kept"; return 1; }
)
expect 0 "#1364: run 2d keeps the pill, and a moment without it" moments_are "120 - " on off
expect 0 "#1364: a pill that came or went is no moment without it" moments_are "120 " on untold
expect 0 "#1364: nor is a list that could not be read" moments_are "120 " on unread
# shellcheck disable=SC2329 # called by the functions under test
live_says() ( # <list> <function of rig-live.sh>, with no web sheet in the pill's page
  work="$scratch/live-says" pid=77 kept_list=$1
  mkdir -p "$work"
  rw() { cat "$scratch/$kept_list.tsv"; }
  js() { echo false; }
  eval "$(from_live native_panel_gone; live_line native_panel_window; live_line sheet_closed; live_line pill_on; live_line pill_off)"
  if [ "$2" = pill_off ]; then pill_off "$work/now.tsv"; else "$2"; fi
)
for f in pill_off native_panel_gone sheet_closed; do
  expect 0 "#1364: $f: gone from the list is gone" live_says off "$f"
  expect 1 "#1364: $f: on screen is not" live_says on "$f"
  expect 1 "#1364: $f: come or gone as the list was read is not" live_says untold "$f"
  expect 1 "#1364: $f: a list not read is not" live_says unread "$f"
done
hidden_is() ( # <what the meeting run keeps of Hyper> <list>
  work="$scratch/hidden-is" pid=77
  d=$work
  rm -rf "$work"
  mkdir -p "$work"
  cp "$scratch/$2.tsv" "$work/windows.tsv"
  branch=$(sed -n '/^    there=0$/,/echo hidden/p' "$root/scripts/rig-live.sh")
  [ -n "$branch" ] || { echo "no lines on a hidden Hyper"; return 1; }
  eval "$branch"
  [ "$(cat "$d/hyper" 2> /dev/null)" = "$1" ]
)
grep -v '^41' "$scratch/off.tsv" > "$scratch/hyper-off.tsv"
cp "$scratch/off.tsv" "$bp/hyper-untold.tsv"
came_or_went hyper-untold.tsv ""
cp "$bp/hyper-untold.tsv" "$scratch"
expect 0 "#1364: a Hyper off the list is hidden" hidden_is hidden hyper-off
expect 0 "#1364: one on screen is not" hidden_is "" off
expect 0 "#1364: one that came or went is not" hidden_is "" hyper-untold
expect 0 "#1364: nor one in a list not read" hidden_is "" unread
status_is 1 "#1364: a words pill that came or went is red" changed good_held 'pill_list held.tsv 452 120 "39\t77\thyperme\t25\t1\t452\t640\t120\t32\tTauri App"; came_or_went held.tsv "Tauri App"' black held
status_is 1 "1364 AC-2: no pill is red" changed good_held 'pill_list held.tsv - 0' black held
status_is 1 "1364 AC-2: a pill of another width is red" changed good_held 'pill_list held.tsv 442 140' black held
status_is 1 "1364 AC-2: a pill off Hyper's middle is red" changed good_held 'pill_list held.tsv 440 120' black held
status_is 1 "1364 AC-2: a pill behind Hyper is red" changed good_held 'sort -n held.tsv > s; mv s held.tsv' black held
status_is 1 "1364 AC-2: a words pill with it is red" changed good_held 'pill_list held.tsv 452 120 "39\t77\thyperme\t25\t1\t452\t640\t120\t32\tTauri App"' black held
status_is 1 "1364 AC-2: a pill that stays is red" changed good_held 'cp held.tsv after.tsv' black held
status_is 1 "1364 AC-2: Hyper drawn under the pill is red" changed good_held 'put hyper-held.txt 90' black held
status_is 1 "1364 AC-2: Hyper not back is red" changed good_held 'put hyper-after.txt 1' black held
status_is 3 "1364 AC-2: Hyper not captured is not measured" changed good_held 'rm hyper-held.txt' black held
status_is 3 "1364: no list is not measured" changed good_held 'rm ./*.tsv' black held
status_is 3 "1364: no look said is not measured" changed good_held : black_pill_verdict held "" 77 "$bp"
status_is 1 "1364 AC-14: a pill's window with the glass look is red" changed good_held : black_pill_verdict held glass 77 "$bp"
status_is 0 "1364 AC-14: none with the glass look is green" changed good_held 'rm held.tsv' black_pill_verdict held glass 77 "$bp"

# 77's pill at so many ms of the first sampler, whose 0 is 5000 on the uptime clock, and three presses 2 s
# apart from 6000 (1000 of the sampler's) on, each with its Escape that long after Fn and the app's marks.
short_up() { # <from> <to>…: a sample at each, and one without the pill after it
  while [ $# -gt 0 ]; do
    printf '%s\t464\t569\t96\t96\t452\t601\t120\t32\n%s\t464\t569\t96\t96\t452\t601\t120\t32\n%s\t464\t569\t96\t96\t-\t-\t-\t-\n' "$1" "$2" "$(($2 + 16))"
    shift 2
  done >> frames.tsv
}
# Three samplers, one after another: the second's 0 is 1000 later than the first's, the third's 2000.
short_frames() { # <from> <to> of each dictation, all on the first's clock; `-` `-` for one never seen
  local n
  : > frames.tsv
  for n in 0 1 2; do
    printf '# clock 170000000%s000\n# uptime %s000.0\n0\t464\t569\t96\t96\t-\t-\t-\t-\n' "$((5 + n))" "$((5 + n))" >> frames.tsv
    if [ $# -gt 1 ]; then
      if [ "$1" != - ]; then short_up "$(($1 - n * 1000))" "$(($2 - n * 1000))"; fi
      shift 2
    fi
  done
}
short_cuts() { # <escape after Fn>…
  local down=6000 after
  : > cuts.txt
  for after in "$@"; do
    printf 'fn down\t%s.0\t1700000%06d.0\nescape\t%s.0\t1700000%06d.0\nfn up\t%s.0\t1700000%06d.0\n' \
      "$down" "$down" "$((down + after))" "$((down + after))" "$((down + 900))" "$((down + 900))" >> cuts.txt
    down=$((down + 2000))
  done
}
short_marks() { # <recording> <turn back> <window off>… after Fn
  local down=6000
  # The held dictation before the three has its marks too.
  printf 'recording\t2000000000\npill turned back\t5000000000\npill window gone\t5180000000\n' > marks.txt
  while [ $# -gt 0 ]; do
    printf 'tap\t%s000000\nrecording\t%s000000\npill turned back\t%s000000\npill window gone\t%s000000\n' \
      "$((down + 2))" "$((down + $1))" "$((down + $2))" "$((down + $3))" >> marks.txt
    down=$((down + 2000)); shift 3
  done
}
good_short() {
  pill_list held.tsv 452 120
  local n
  for n in 1 2 3; do pill_list "after-$n.tsv" - 0; put "hyper-after-$n.txt" 90; done
  (cd "$bp" && short_cuts 40 60 80 && short_marks 10 90 280 10 110 300 10 130 320 && short_frames 1030 1270 3030 3290 5030 5310)
  printf 'cancelled\ncancelled\ncancelled\n' > "$bp/outcomes.txt"
}
# Turned back 163, 170 and 180 ms after `recording`.
whole='short_marks 10 173 363 10 180 370 10 190 380; short_frames 1030 1350 3030 3360 5030 5370'
# Each with its window there until after Fn is let go.
stuck='short_marks 10 90 990 10 110 300 10 130 320; short_frames 1030 1980 3030 3290 5030 5310'
while IFS='|' read -r want change name; do
  status_is "$want" "1435 AC-3: $name" changed good_short "$change" black cut_short
done << 'EOF'
0|:|three changes cut short, and Hyper alone after them
3|eval "$whole"|a pill that never turned back while it opened is not measured
0|short_marks 10 172 362 10 180 370 10 190 380; short_frames 1030 1350 3030 3360 5030 5370|one turned back 162 ms after recording was cut short, and one is enough
1|eval "$stuck"|a pill still there when Fn is let go is red
1|eval "$stuck"; sed -i.old "/window gone/d" marks.txt|so is one whose marks were lost
1|short_frames 1030 1900 3030 3290 5030 5310|so is one seen just as Fn is let go
3|short_frames 1030 1899 3030 3290 5030 5310; short_marks 10 90 900 10 110 300 10 130 320|one seen until then, with its window off as Fn is let go, is not measured
3|eval "$stuck"; printf "cancelled\ncancelled\nfailed\n" > outcomes.txt|one that stays after a dictation that failed is not Escape's
1|eval "$stuck"; printf "failed\ncancelled\ncancelled\n" > outcomes.txt|the newest outcome is the last cut's
3|sed -i.old "10d" marks.txt|a lost turn back is not measured
3|sed -i.old "/window gone/d" marks.txt|nor a lost going of the window
3|sed -i.old "/^recording/d" marks.txt|nor a lost recording
3|sed -i.old 6p marks.txt|nor a mark twice there
3|rm marks.txt|nor no marks at all
3|short_marks 10 90 280 10 110 300 140 130 320|nor a turn back before recording
3|short_marks 10 39 280 10 110 300 10 130 320|nor one before its Escape
3|short_marks 10 90 80 10 110 300 10 130 320|nor a window gone before the turn back
3|short_frames 1090 1270 3110 3290 5130 5310|a turn back before the pill was seen cuts nothing
0|short_frames 1090 1270 3110 3290 5129 5310|one seen 1 ms before it does
3|short_frames|a pill that was never seen is not measured
0|short_cuts 5 60 80|an Escape before recording can still cut one short
1|cp held.tsv after-3.tsv|a pill that does not go is red
1|cp held.tsv after-1.tsv|so is one that the next dictation took away
1|put hyper-after-3.txt 1|neither of them is red
1|put hyper-after-1.txt 1|so is a Hyper that the next dictation brought back
3|rm hyper-after-2.txt|Hyper not captured is not measured
3|: > after-2.tsv|nor no list of the windows
1|cp held.tsv after-2.tsv; rm marks.txt hyper-after-3.txt|a pill that does not go is red whatever else was lost
1|cp held.tsv after-2.tsv; rm cuts.txt|also with no times of the presses
1|short_frames 1030 1270 3030 3290 5030 5980; short_marks 10 90 280 10 110 300 10 130 990|so is the third when it stays
1|short_frames 1030 1980 3030 3290 5030 5310; short_marks 10 540 990 10 110 300 10 130 320|so is one that turned back 360 ms before Fn was let go
3|short_frames 1030 1980 3030 3290 5030 5310; short_marks 10 541 990 10 110 300 10 130 320|one that turned back 359 ms before may be on its way
3|short_frames 1030 1980 3030 3290 5030 5310; short_marks 10 950 1140 10 110 300 10 130 320|nor is one that turned back once Fn was let go
0|short_frames - - 3030 3290 5030 5310; sed -i.old "5,7d" marks.txt|one never shown, with no marks of a pill, does not stop the other two
3|short_frames - - 3030 3290 5030 5310; sed -i.old "6d" marks.txt|one never seen that has half its marks does
3|short_frames - - 3030 3290 5030 5310; sed -i.old "7d" marks.txt|so does one with the other half
3|short_frames - - 3030 3290 5030 5310; sed -i.old "6,7d" marks.txt|so does one that recorded and never had a pill
3|printf "cancelled\nfailed\ncancelled\n" > outcomes.txt|one dictation that failed is not measured
3|rm outcomes.txt|nor no word on how they ended
3|rm cuts.txt|no times of the presses is not measured
3|short_cuts 40 60|nor with one press's missing
3|sed -i.old 9d cuts.txt|nor with a time cut off
3|rm frames.tsv|nor without the sampler
3|sed -i.old "/uptime/d" frames.tsv|nor without its uptime
3|sed -i.old "/# clock 1700000006000/d" frames.tsv|nor without one sampler's clock
3|sed -i.old "s/^# clock 1700000007000/# clock 1700000007011/" frames.tsv|nor with the third's clock 11 ms off
0|sed -i.old "s/^# clock 1700000007000/# clock 1700000007010/" frames.tsv|10 ms off is near enough
EOF
expect 0 "1435 AC-3: a green one says how soon the app acted on each Escape" says_is "short cut 1, Escape 40 after Fn: 50.0 from Escape to the turn back, 80.0 from recording to it, 190.0 from it to the window off, seen from 30.0 to 270.0 after Fn" changed good_short : black cut_short
printf 'x\0pill turned back\0pill window gone\0' > "$scratch/with-marks"
printf 'x\0pill turned back\0' > "$scratch/one-mark"
expect 0 "#1435: a build with the pill's marks is started" pill_marks_in "$scratch/with-marks"
expect 1 "#1435: one with a single mark is not" pill_marks_in "$scratch/one-mark"
# The app adds to the marks' file and may never make it, and only a build that holds them is started.
marks_begun() { # <rig-live.sh>
  awk '/^: > "\$pills\/marks.txt"$/ { made = 1 } /^if ! pill_marks_in "\$binary"; then$/ { asked = made }
       /^elif .*HYPERME_PERF_LOG="\$pills\/marks.txt" start_app black-pill / { ok = asked } END { exit !ok }' "$1"
}
expect 0 "#1435: the marks' file is there before the app, and the build is asked for them" marks_begun "$here/scripts/rig-live.sh"
for broken in '/^: > .*marks.txt"$/d' 's/^if ! pill_marks_in .*/if false; then/'; do
  sed "$broken" "$here/scripts/rig-live.sh" > "$scratch/marks.sh"
  expect 1 "#1435: a start without that is caught ($broken)" marks_begun "$scratch/marks.sh"
done
# Once `gesture cut` has Fn down nothing ends it before Fn is let go. Read from the source, as above.
lets_fn_go() { # <swift file>
  awk '/^case "cut":/ { on = 1; next } /^(case|default)/ { on = 0 } !on || /^[[:space:]]*\/\// { next }
       /signal\(stop, SIG_IGN\)/ { kept = !down }
       /press\.post\(/ { down = 1 }
       down && !gone && /fail\(|usage\(|exit\(|guard|return|throw|try|!$|! / { early++ }
       /release\.post\(/ { gone = 1 }
       END { exit !(kept && down && gone && !early) }' "$1"
}
expect 0 "1435: a cut lets Fn go whatever happens" lets_fn_go "$here/rig/fixture/Gesture.swift"
for broken in '/SIG_IGN/d' '/release.post(/d' 's/^    let cut = uptime()/    guard ms > 0 else { exit(1) }/'; do
  sed "$broken" "$here/rig/fixture/Gesture.swift" > "$scratch/cut.swift"
  expect 1 "1435: a cut without that is caught ($broken)" lets_fn_go "$scratch/cut.swift"
done

good_buttons() {
  local s
  for s in finish cancel; do
    pill_list "$s/free.tsv" 442 140
    pill_list "$s/middle.tsv" 442 140
    pill_list "$s/after.tsv" - 0
    put "$s/clicked" yes
    put "$s/presses.txt" ""
  done
  put finish/value.txt "The words."
  put cancel/value.txt ""
  put finish/done.txt 1
  put cancel/done.txt 0
}
buttons() { changed good_buttons "$1" black buttons "The words."; }
status_is 0 "1364 AC-3: ✓ pastes once and ✕ nothing" buttons :
status_is 1 "1364 AC-3: a hands-free pill of 120 pt is red" buttons 'pill_list finish/free.tsv 452 120'
status_is 1 "1364 AC-3: a click between the buttons that ends it is red" buttons 'pill_list cancel/middle.tsv - 0'
status_is 1 "1364 AC-3: one that opens the panel is red" buttons 'pill_list finish/middle.tsv 442 140 "60\t77\thyperme\t25\t1\t302\t60\t420\t500\tQuick panel"'
status_is 1 "#1364: so is a panel that came or went" buttons 'pill_list finish/middle.tsv 442 140 "60\t77\thyperme\t25\t1\t302\t60\t420\t500\tQuick panel"; came_or_went finish/middle.tsv "Quick panel"'
status_is 1 "1364 AC-3: words pasted twice are red" buttons 'put finish/value.txt "The words.The words."'
status_is 1 "1364 AC-3: words pasted by ✕ are red" buttons 'put cancel/value.txt "The words."'
status_is 1 "1364 AC-3: a dictation done by ✕ is red" buttons 'put cancel/done.txt 1'
status_is 1 "1364 AC-3: a field never read is red" buttons 'rm cancel/value.txt'
status_is 1 "1364 AC-3: a button not clicked is red" buttons 'rm finish/clicked'
status_is 1 "1364 AC-3: a press that came through is red" buttons 'put finish/presses.txt "mousedown at=570,617"'

good_second() {
  local m s
  for m in full reduced; do
    put "$m/motion.txt" "$m"
    for s in finish cancel; do
      pill_list "$m/$s/free.tsv" 442 140
      put "$m/$s/gap.txt" 251
      put "$m/$s/presses.txt" ""
      printf 'mousedown at=570,617\n' > "$bp/$m/$s/later.txt"
      pill_state "$m/$s/before" 3,2
      pill_state "$m/$s/after" 3,2
    done
    pill_state "$m/finish/after" 40,0
  done
}
second() { changed good_second "$1" black second_click; }
status_is 0 "1364 AC-5: a second click is dropped, a later one lands" second :
status_is 1 "1364 AC-5: a second click that comes through is red" second 'cp full/cancel/later.txt full/cancel/presses.txt'
status_is 1 "1364 AC-5: the same with Reduce motion on" second 'cp full/cancel/later.txt reduced/finish/presses.txt'
status_is 1 "1364 AC-5: a selection that changed after ✕ is red" second 'pill_state full/cancel/after 9,0'
status_is 1 "1364 AC-5: a caret away from the pasted words is red" second 'pill_state full/finish/after 9,0'
status_is 1 "1364 AC-5: a later click that never lands is red" second 'put reduced/cancel/later.txt ""'
status_is 1 "1364 AC-5: a log of presses not kept is red" second 'rm full/finish/presses.txt'
status_is 3 "1364 AC-5: clicks too far apart are not measured" second 'put full/finish/gap.txt 420'
status_is 3 "1364 AC-5: Reduce motion not on is not measured" second 'put reduced/motion.txt full'
status_is 3 "1364 AC-5: no second click is not measured" second 'rm full/cancel/gap.txt'

good_beside() {
  local hyper_x=916
  pill_list box/before.tsv - 0 quick
  pill_list box/held.tsv 916 96 quick
  pill_list click/clicked.tsv 916 96
  put box/said.txt "The words."
  put box/value.txt ""
  put click/said.txt ""
  put click/value.txt ""
  put click/clip.txt "The words."
}
beside() { changed good_beside "$1" black beside_panel "The words."; }
status_is 0 "1364 AC-8: the pill beside the panel, and a click that closes it" beside :
status_is 1 "1364 AC-8: a pill over the panel is red" beside 'hyper_x=868 pill_list box/held.tsv 868 96 quick'
status_is 1 "1364 AC-8: a pill wider than the cell is red" beside 'hyper_x=916 pill_list box/held.tsv 904 120 quick'
status_is 1 "1364 AC-8: a panel that moved is red" beside 'hyper_x=916 pill_list box/held.tsv 916 96 "60\t77\thyperme\t25\t1\t480\t100\t420\t520\tQuick panel"'
status_is 1 "1364 AC-8: words that miss the box are red" beside 'put box/said.txt ""'
status_is 1 "1364 AC-8: words in the fixture are red" beside 'put box/value.txt "The words."'
status_is 1 "1364 AC-8: a click that ends the dictation is red" beside 'hyper_x=916 pill_list click/clicked.tsv - 0'
status_is 1 "1364 AC-8: a panel left open is red" beside 'hyper_x=916 pill_list click/clicked.tsv 916 96 quick'
status_is 1 "#1364: one that came or went is not closed" beside 'hyper_x=916 pill_list click/clicked.tsv 916 96 quick; came_or_went click/clicked.tsv "Quick panel"'
status_is 1 "1364 AC-8: words not on the clipboard are red" beside 'put click/clip.txt "before"'
status_is 1 "1364 AC-8: words in the closed box are red" beside 'put click/said.txt "The words."'
status_is 3 "1364 AC-8: a box never reached is not measured" beside 'rm box/before.tsv'

# frames of a drag: Hyper goes <step> pt a sample; the pill comes at the 5th, <slip> pt off at the 9th.
drag_frames() { # <step> <slip> <first sample with the pill>
  rm -rf "$bp"
  mkdir -p "$bp"
  pill_list during.tsv 452 120
  awk -v step="$1" -v slip="$2" -v from="$3" 'BEGIN {
    print "# usable 0 25 1024 677"
    for (i = 1; i <= 20; i++) {
      x = 464 - step * i
      printf "%d\t%.1f\t569.0\t96.0\t96.0\t", i * 16, x
      if (i < from) print "-\t-\t-\t-"; else printf "%.1f\t601.0\t120.0\t32.0\n", x - 12 + (i == 9 ? slip : 0)
    }
  }' > "$bp/frames.tsv"
  black dragged
}
status_is 0 "1364 AC-9: a pill that keeps its offset is green" drag_frames 10 0.9 5
status_is 1 "1364 AC-9: one that slips 1.5 pt is red" drag_frames 10 1.5 5
status_is 1 "1364 AC-9: a drag with no pill is red" drag_frames 10 0 99
status_is 3 "1364 AC-9: a pill there before the drag is not measured" drag_frames 10 0 1
status_is 3 "1364 AC-9: a Hyper that did not move is not measured" drag_frames 0 0 5

good_focus() {
  pill_list held.tsv 452 120
  pill_list clicked.tsv 452 120
  pill_list free.tsv 442 140
  put clicked yes
  put presses.txt ""
  local s
  for s in before held clicked; do pill_state "$s" 3,2; done
  for s in rest free; do pill_state "$s" 5,1; done
}
focus_kept() { changed good_focus "$1" black keeps_focus; }
status_is 0 "1364 AC-11: the fixture keeps the keyboard and its selection" focus_kept :
status_is 1 "1364 AC-11: a selection that changed while held is red" focus_kept 'pill_state clicked 9,0'
status_is 1 "1364 AC-11: and hands-free" focus_kept 'pill_state free 9,0'
status_is 1 "1364 AC-11: a keyboard lost is red" focus_kept 'pill_state held 3,2 0'
status_is 1 "1364 AC-11: a press that came through is red" focus_kept 'put presses.txt "mousedown at=458,617"'
status_is 1 "1364 AC-11: a click that ends the dictation is red" focus_kept 'pill_list clicked.tsv - 0'
status_is 1 "#1364: a panel that came or went at the click is red" focus_kept 'pill_list clicked.tsv 452 120 quick; came_or_went clicked.tsv "Quick panel"'
status_is 1 "1364 AC-11: a pill not clicked is red" focus_kept 'rm clicked'

good_full() {
  fixture_at='0\t0\t1024\t768' pill_list full.tsv 452 120
  pill_list space.tsv 452 120
}
full() { changed good_full "$1" black full_screen 1024; }
status_is 0 "1364 AC-15: the pill over a full-screen window and after a change of Space" full :
status_is 1 "1364 AC-15: no pill over the full screen is red" full 'fixture_at="0\t0\t1024\t768" pill_list full.tsv - 0'
status_is 1 "1364 AC-15: a pill behind the window is red" full 'sort -n full.tsv > s; mv s full.tsv'
# shellcheck disable=SC2016 # awk's own fields, in the folder changed evals in
status_is 1 "#1364: a full-screen window that came or went has no order" full 'awk -F"\t" -v OFS="\t" "\$3 == \"fixture\" { \$5 = \"?\" } { print }" full.tsv > s; mv s full.tsv'
status_is 1 "1364 AC-15: a pill lost with the Space is red" full 'pill_list space.tsv - 0'
status_is 3 "1364 AC-15: a fixture that never filled the screen is not measured" full 'pill_list full.tsv 452 120'
status_is 3 "1364 AC-15: one that never left it is not measured" full 'cp full.tsv space.tsv'

# --- R-10: a quarantined check still runs and is reported, and does not turn the run red -------
printf 'live::one\nlive::two\n' > "$scratch/checks-q.txt"
q_run() { # <quarantined names> <report lines...>
  tap="$scratch/q.tap"
  echo "# live" > "$tap"
  local q=$1
  shift
  for l in "$@"; do echo "$l" >> "$tap"; done
  failures=0
  live_verdict "$scratch/checks-q.txt" "$q" > "$scratch/q.out"
}
expect 0 "R-10: a quarantined check that failed does not turn the run red" q_run "two" "ok one" "not ok two"
expect 0 "R-10: a quarantined check not measured does not turn the run red" q_run "two" "ok one" "ok two # SKIP not measured: x"
expect 1 "R-10: another check that failed is still red" q_run "two" "not ok one" "ok two"
expect 1 "R-10: a quarantined check that did not report is still red" q_run "two" "ok one"
expect 1 "R-10: with nothing quarantined, a failure is red" q_run "" "ok one" "not ok two"
q_said() { q_run "two" "ok one" "not ok two"; grep -qx "not ok two (quarantined)" "$scratch/q.out"; }
expect 0 "R-10: a quarantined failure is still said, marked quarantined" q_said

# --- Design 9: one retry; a check that passes only on the retry is unreliable ------------------
printf '# live\nok one\nnot ok two\nok three # SKIP not measured: x\nnot ok four\n# exit 1\n' > "$scratch/first.tap"
printf '# live\nok one\nok two\nok three\nnot ok four\n# exit 1\n' > "$scratch/second.tap"
flaky_are() { [ "$(unreliable_checks "$scratch/first.tap" "$scratch/second.tap" | tr '\n' ' ')" = "$1" ]; }
expect 0 "R-10: a check red first and ok on the retry is unreliable, a check red twice is not" flaky_are "three two "
printf '# live\nok one\n' > "$scratch/green.tap"
# The workflow calls these under bash -e: an answer of "none" is still status 0 (trial 8 stopped on it).
printf '# live\nok one # SKIP not measured: no-approved\nnot ok two\n# exit 1\n' > "$scratch/e1.tap"
printf '# live\nok one # SKIP not measured: no-approved\nnot ok two\n# exit 1\n' > "$scratch/e2.tap"
printf 'live::one\nlive::two\n' > "$scratch/checks-e.txt"
under_e() { bash -ec '. "$1/scripts/rig-e2e-lib.sh"; . "$1/scripts/rig-live-lib.sh"; unreliable_checks "$2" "$3" > /dev/null; merge_reports "$4" "$2" "$3" > /dev/null; tracking_body "$2" /dev/null > /dev/null' x "$here" "$scratch/e1.tap" "$scratch/e2.tap" "$scratch/checks-e.txt"; }
expect 0 "R-10: unreliable_checks, merge_reports and tracking_body return 0 when nothing is unreliable, under bash -e" under_e
none_flaky() { [ -z "$(unreliable_checks "$scratch/green.tap" "$scratch/green.tap")" ]; }
expect 0 "R-10: a first run all ok leaves nothing unreliable" none_flaky

# --- AC-31: the native look ----------------------------------------------------------------------
# #1251: one round on the runner's 1024 pt screen: the panel beside Hyper at 212 spans 268 to 688,
# and a Draft beside Hyper at home, 512, spans 302 to 722.
follows() { # <Draft's x> <the notes, comma separated> [<panel's old x>]
  rm -rf "$scratch/follows" && mkdir "$scratch/follows"
  printf '{"role":"AXWindow","frame":[%s,100,420,520]}\n' "${3:-268}" > "$scratch/follows/1-panel.jsonl"
  echo "$2" | jq -Rc --argjson x "$1" 'split(",") | map({what: ., x: $x, y: 100, w: 420, h: 520})' > "$scratch/follows/1-log.json"
  echo "512 700" > "$scratch/follows/1-hyper.txt"
  draft_follows_verdict "$scratch/follows"
}
status_is 0 "#1251: a Draft beside Hyper's new place is green" follows 302 hyper_moved,closed,draft
status_is 1 "#1251: a Draft at the panel's old place is red" follows 268 hyper_moved,closed,draft
status_is 3 "#1251: a Draft that opened before Hyper moved is not measured" follows 302 closed,draft,hyper_moved
status_is 3 "#1251: a Draft that opened once the panel had followed is not measured" follows 302 hyper_moved,place,closed,draft
status_is 3 "#1251: no Draft is not measured" follows 302 hyper_moved,closed
status_is 3 "#1251: an old place centred on Hyper's new one is not measured" follows 302 hyper_moved,closed,draft 302
# AC-13: every start's opens in a file of its own, its first one apart.
opens() { # <web|native> <first of each start> <each of the rest, by turns...>
  local side=$1 first=$2 s n
  shift 2
  for ((s = 1; s <= OPEN_MS_STARTS; s++)); do
    echo "$first" > "$scratch/open-ms-$side-$s.tsv"
    for ((n = 0; n < OPEN_MS_OPENS; n++)); do
      set -- "$@" "$1"
      echo "$1" >> "$scratch/open-ms-$side-$s.tsv"
      shift
    done
  done
}
open_case() {
  status_is "$1" "$2" panel_open_verdict "$scratch"
  cp "$scratch/out" "$scratch/said"
}
says() { grep -qF "$1" "$scratch/said"; } # what the last open_case printed
opens web 150.0 50.0 60.0
opens native 120.0 45.0 55.0
open_case 0 "AC-13: the native panel faster than the web one is green"
opens native 120.0 66.6 76.6
open_case 0 "AC-13: slower by less than a frame is green"
expect 0 "AC-13: a green one prints both medians" says "ordinary opens, 60 each: web median 55.0 ms, native 71.6"
expect 0 "AC-13: and the difference with its interval" says "native slower by 16.6 ms (95% interval "
opens native 120.0 66.8 76.8
open_case 1 "AC-13: slower by more than a frame is red"
expect 0 "AC-13: a red one prints the difference too" says "native slower by 16.8 ms (95% interval "
opens native 900.0 45.0 55.0
open_case 0 "AC-13: a slow first open is not red"
expect 0 "AC-13: a slow first open is printed" says "first opens, 6 each, not judged: web median 150.0 ms, native 900.0"
opens native 120.0 45.0 55.0
sed -i.bak '$d' "$scratch/open-ms-native-4.tsv"
open_case 1 "AC-13: one open too few is red"
expect 0 "AC-13: and names its start" says "native, start 4: 10 of 11 opens timed"
opens native 120.0 45.0 55.0
rm "$scratch/open-ms-native-6.tsv"
open_case 1 "AC-13: a start with no times is red"
expect 0 "AC-13: and names it" says "native, start 6: 0 of 11 opens timed"
opens native 120.0 45.0 55.0
sed -i.bak '$s/.*/x/' "$scratch/open-ms-native-2.tsv"
open_case 1 "AC-13: a time that is no number is red"
expect 0 "AC-13: and its start does not count" says "native, start 2: 0 of 11 opens timed"
enough_opens() { [ $((OPEN_MS_STARTS * OPEN_MS_OPENS)) -ge 60 ] && [ "$OPEN_MS_STARTS" -ge 6 ]; }
expect 0 "AC-13 (the coordinator, 25 December 2026): at least 60 ordinary opens and 6 first ones a side" enough_opens
open_order() { [ "$(for s in 1 2 3 4; do open_sides "$s"; done | paste -sd ' ' -)" = "web native native web web native native web" ]; }
expect 0 "AC-13: the two panels take turns, and turns at going first" open_order
printf 'click\t1000000\ndrawn panel\t21500000\ndrawn panel\t30000000\nclick\t40000000\nclick\t50000000\ndrawn panel\t60000000\n' > "$scratch/marks.tsv"
marks_named() { # the names run 2g reads are the ones the app writes
  grep -qF 'DrawnMark.write("drawn panel"' "$here/crates/hyperme-platform/swift/HyperMeBubble/Sources/HyperMeBubble/QuickPanelController.swift" &&
    grep -qF 'mark("click")' "$here/app/src-tauri/src/native_bubble.rs" &&
    grep -qF 'mark="drawn panel"' "$here/scripts/rig-live.sh" && grep -qF 'mark="drawn sheet"' "$here/scripts/rig-live.sh"
}
expect 0 "AC-13: the marks run 2g reads are the ones the app writes" marks_named
if [ "$(open_times "$scratch/marks.tsv" "drawn panel" | paste -sd ' ' -)" = "20.5 10.0" ]; then pass "AC-13: each click to the first frame after it"; else fail "AC-13: each click to the first frame after it"; fi
cat > "$scratch/look.jsonl" <<'EOF'
{"role":"AXWindow","frame":[500,100,420,520]}
{"id":"date","frame":[512,110,180,20]}
{"id":"open-home","frame":[800,108,108,24]}
{"id":"row:event:e1","frame":[508,180,404,56]}
{"id":"join:event:e1","frame":[850,198,50,28]}
{"id":"row:mail:m1","frame":[508,260,404,84]}
EOF
ignored_is() { [ "$(panel_look_ignored "$scratch/look.jsonl")" = "$1" ]; }
expect 0 "AC-12: the date, the event's words and the mail's age are left out" ignored_is "420 12,10,288,20 8,80,342,56 316,160,96,28"
sed -i.bak '/"date"/d' "$scratch/look.jsonl"
expect 1 "AC-12: a tree without the date says nothing" panel_look_ignored "$scratch/look.jsonl"
printf 'panel diff 400 100000\n' > "$scratch/look.txt"
status_is 1 "AC-12: the panel has a tighter limit" look_verdict "$scratch/look.txt" panel 3
# look_verdict <results>: one line a window, `<name> <result>` as rig-live.sh writes it from
# `rig-windows.swift compare`: `diff <differing> <total>`, `size <capture> <approved>`,
# `no-capture` or `no-approved`.
look_is() { # <status> <name> <result lines...>
  local want=$1 name=$2
  shift 2
  printf '%s\n' "$@" > "$scratch/look.txt"
  status_is "$want" "$name" look_verdict "$scratch/look.txt"
}
look_is 0 "AC-31: the three windows as approved are green" "bubble diff 0 36864" "pill diff 12 152640" "card diff 0 200000"
look_is 1 "AC-31: a window over the share of changed pixels is red" "bubble diff 0 36864" "pill diff 2000 152640" "card diff 0 200000"
look_is 1 "AC-31: a window of another size is red" "bubble size 96x96 128x128" "pill diff 0 1" "card diff 0 1"
look_is 3 "AC-31: a window with no approved image is not measured" "bubble no-approved" "pill diff 0 1" "card diff 0 1"
look_is 3 "AC-31: a window that could not be captured is not measured" "bubble diff 0 1" "pill no-capture" "card diff 0 1"
look_is 1 "AC-31: a window captured blank (one or two colours for 3 s) is red" "bubble diff 0 1" "pill flat" "card diff 0 1"
look_is 1 "AC-31: a blank capture with its attempts' colour counts is red" "bubble diff 0 1" "pill flat 1 1 2 1 1 1 1" "card diff 0 1"
# AC-8b-1: the app's memory is the app with its WebKit helpers; without a helper it is not a total.
total_is() { # <expected> <app pid> <"pid kib" lines (|)>
  [ "$(printf '%s' "$3" | tr '|' '\n' | memory_total "$2")" = "$1" ]
}
# The helpers: those macOS holds responsible with the app. Run from a shell (the runner), the app
# and its helpers are all held against the shell's app, never the app's own pid (trials 9, 10).
helpers_are() { # <expected (space)> <app pid> <"pid responsible" lines (|)>
  [ "$(printf '%s' "$3" | tr '|' '\n' | hm_helpers_of "$2" | tr '\n' ' ' | sed 's/ $//')" = "$1" ]
}
expect 0 "AC-8b-1: a helper held against the app is the app's (an app launched from the Finder)" helpers_are "9" 7 "7 7|9 7|11 50"
expect 0 "AC-8b-1: a helper held against the app's own responsible process is the app's (run from a shell)" helpers_are "9" 7 "7 3|9 3|11 50"
expect 0 "AC-8b-1: with the app's own line missing, only helpers held against the app count" helpers_are "9" 7 "9 7|11 50"
expect 0 "AC-8b-1: no helper is none" helpers_are "" 7 "7 3|11 50"
# hm_responsible_pids (scripts/sample-lib.sh, shared with the budget nightly) takes the same rule,
# through a compiled responsible-pid when HM_RESPONSIBLE_PID names one (review 2 of PR 962).
# shellcheck disable=SC2016 # a script, written as is
printf '#!/bin/sh\nfor p in "$@"; do case $p in 7) echo "7 3" ;; 9) echo "9 3" ;; 11) echo "11 50" ;; esac; done\n' > "$scratch/resp"
chmod +x "$scratch/resp"
shared_rule() { [ "$(hm_webkit_pids() { printf '9\n11\n'; }; HM_RESPONSIBLE_PID="$scratch/resp" hm_responsible_pids 7 | tr '\n' ' ')" = "9 " ]; }
expect 0 "AC-8b-1: sample-lib's helpers of an app run from a shell are found, with a compiled tool" shared_rule
# footprint's exact reading: in bytes, not rounded to the MB (review 2 of PR 962).
exact_is() { [ "$(printf '%s\n' "$1" | hm_footprint_parse)" = "$2" ]; }
expect 0 "AC-8b-1: a footprint in bytes reads to the KiB" exact_is "zsh [50658]: 64-bit    Footprint: 3834216 B (16384 bytes per page)" 3744
mkdir -p "$scratch/fpbin"
# shellcheck disable=SC2016 # a script, written as is
printf '#!/bin/sh\ncase "$*" in *"-f bytes"*) echo "x [1]: 64-bit    Footprint: 2048000 B (16384 bytes per page)" ;; *) echo "x [1]: 64-bit    Footprint: 2 MB (16384 bytes per page)" ;; esac\n' > "$scratch/fpbin/footprint"
chmod +x "$scratch/fpbin/footprint"
# shellcheck disable=SC2030,SC2031 # each test sets its own, in a shell of its own
asks_bytes() { [ "$(PATH="$scratch/fpbin:$PATH" hm_footprint_exact_kib 1)" = 2000 ]; }
expect 0 "AC-8b-1: the soak's reading asks footprint for bytes" asks_bytes
expect 0 "AC-8b-1: a footprint in MB still reads" exact_is "hyperme [1]: 64-bit    Footprint: 24 MB (16384 bytes per page)" 24576
# Crash files: the app's own, the system's of a HyperMe process and of a WebKit helper, since the
# job began (review 2 of PR 962: a helper that crashes and restarts reads as less memory).
crash_case() { # <expected count>; files made in a made-up home and work folder
  local w="$scratch/cw-$RANDOM" r="$scratch/cr-$RANDOM"
  mkdir -p "$w/run3/logs/crashes" "$r"
  touch -t 202601010000 "$r/hyperme-old.ips" "$r/com.apple.WebKit.WebContent-old.ips"
  touch "$w/mark"
  touch "$r/Safari-new.ips"
  case "$2" in
    app) touch "$w/run3/logs/crashes/one.txt" ;;
    hyperme) touch "$r/hyperme-2026-12-12.ips" ;;
    webkit) touch "$r/com.apple.WebKit.WebContent-2026-12-12.ips" ;;
  esac
  [ "$(crash_files "$w" "$r" "$w/mark")" = "$1" ]
}
expect 0 "AC-8b-1: no new crash file is 0" crash_case 0 none
expect 0 "AC-8b-1: the app's own crash file counts" crash_case 1 app
expect 0 "AC-8b-1: a system report of HyperMe since the job began counts" crash_case 1 hyperme
expect 0 "AC-8b-1: a system report of a WebKit helper since the job began counts" crash_case 1 webkit
expect 0 "AC-8b-1: the app and its helpers are summed" total_is 125000 7 "7 25000|9 100000"
expect 0 "AC-8b-1: no helper read is no total (trial 9 read 24 MB)" total_is "" 7 "7 24576"
expect 0 "AC-8b-1: the app not read is no total" total_is "" 7 "7 |9 100000"
expect 0 "AC-8b-1: a helper not read is no total" total_is "" 7 "7 25000|9 "
look_is 1 "AC-31: red wins over not measured" "bubble size 1x1 2x2" "pill no-capture" "card diff 0 1"
look_is 3 "AC-31: a window missing from the results is not measured" "bubble diff 0 1" "pill diff 0 1"
look_is 3 "AC-31: an unreadable result is not measured" "bubble diff x 1" "pill diff 0 1" "card diff 0 1"
look_is 3 "AC-31: no results at all are not measured" ""
look_is 1 "AC-31: the share is a share of the window, not a count" "bubble diff 0 100" "pill diff 2 100" "card diff 0 100"

# AC-31: which window is captured, from a window list (trial 6's shape: the bubble, the pill's
# panel, and a window off screen).
printf '42\t5433\thyperme\t0\t0\t0\t268\t500\t500\t\n41\t5433\thyperme\t19\t1\t464\t600\t96\t96\t\n39\t5433\thyperme\t25\t1\t332\t486\t360\t106\tTauri App\n7\t99\tFixture\t0\t1\t0\t0\t480\t200\tFixture\n' > "$scratch/w.tsv"
window_is() { [ "$("$1" "$scratch/w.tsv" "$2")" = "$3" ]; }
expect 0 "AC-31: the bubble's window is the square one above normal windows" window_is bubble_window 5433 41
expect 0 "AC-31: the pill's panel is the app's other window on screen above normal windows" window_is panel_window 5433 39
expect 1 "AC-31: another app's windows are never taken" window_is panel_window 99 7
printf '39\t5433\thyperme\t25\t1\t0\t0\t360\t106\t\n40\t5433\thyperme\t25\t1\t0\t0\t360\t200\t\n' > "$scratch/w2.tsv"
two_panels() { ! panel_window "$scratch/w2.tsv" 5433; }
expect 0 "AC-31: two candidate panels are no answer" two_panels

# --- Design 9: idle, with wide limits on a shared runner (130 MB, 2% of one core) --------------
status_is 0 "design 9: idle at 120 MB and 1.5% is green" idle_verdict 122880 1.5
status_is 1 "design 9: idle over 130 MB is red" idle_verdict 133121 0.1
status_is 1 "design 9: idle over 2% is red" idle_verdict 100000 2.01
status_is 0 "design 9: idle at exactly the limits is green" idle_verdict 133120 2.00
status_is 3 "design 9: a memory reading it could not take is not measured" idle_verdict "" 0.5
status_is 3 "design 9: a processor reading it could not take is not measured" idle_verdict 100000 "n/a"
# #1002: the idle processor reading from two samples of the processes' CPU seconds. A falling one
# (a sampled process left inside the window) is not measured, never 0%.
cpu_is() { [ "$(idle_cpu_pct "$1" "$2" 60)" = "$3" ]; }
expect 0 "#1002: 0.6 s of processor time in a minute is 1.00%" cpu_is 10.0 10.6 1.00
expect 0 "#1002: no processor time in a minute is 0.00%" cpu_is 10.0 10.0 0.00
expect 0 "#1002: a falling reading gives none" cpu_is 10.6 10.0 ""
expect 0 "#1002: a sample it could not take gives none" cpu_is "" 10.0 ""
expect 0 "#1002: a sample that is not a number gives none" cpu_is abc 10.0 ""
fell_not_measured() { idle_verdict 100000 "$(idle_cpu_pct 10.6 10.0 60)" > /dev/null; [ $? -eq 3 ]; }
expect 0 "#1002: a falling reading makes idle not measured" fell_not_measured

# --- Design 4.1: the budget report on the run's own traces, with --require key_down -------------
bjson() { # <key_down status> <p50> <p90>
  printf '{"verdict":"x","periods":[{"name":"window","measures":{"key_down":{"status":"%s","count":30,"p50_ms":%s,"p90_ms":%s}}}]}\n' "$1" "$2" "$3" > "$scratch/b.json"
}
budgets_is() { # <status> <case> <key_down status> <report exit>
  bjson "$3" 60 90
  status_is "$1" "$2" budgets_verdict "$scratch/b.json" "$4"
}
budgets_is 0 "design 4.1: key-down measured within its thresholds is green" ok 0
budgets_is 0 "design 9: key-down measured over its thresholds is said, not red (the runner is not the owner's Mac)" red 1
budgets_is 1 "design 4.1: key-down with too few rows is red (--require)" too_few 1
budgets_is 1 "design 4.1: key-down not measured is red" not_measured 1
budgets_is 3 "design 4.1: a report that could not read the store is not measured" ok 2
no_json() { rm -f "$scratch/b.json"; budgets_verdict "$scratch/b.json" 0; }
status_is 3 "design 4.1: no report written is not measured" no_json
said_values() { bjson red 410 820; budgets_verdict "$scratch/b.json" 1 | grep -q "median 410 ms, 90th percentile 820 ms"; }
expect 0 "design 4.1: the report's key-down numbers are said" said_values

# Design 9: the report read after the retry: each listed check's line from the first run when it
# was ok there, else the retry's; `# live` first, `# exit N` last from the merged lines.
printf 'live::one\nlive::two\nlive::soak\n' > "$scratch/checks-m.txt"
printf '# live\nok one\nnot ok two\n#   why two\nnot ok soak\n# exit 1\n' > "$scratch/m1.tap"
printf '# live\nnot ok one\nok two\nok soak # SKIP not measured: not run on the retry\n# exit 1\n' > "$scratch/m2.tap"
merged_is() { [ "$(merge_reports "$scratch/checks-m.txt" "$scratch/m1.tap" "$scratch/m2.tap" | tr '\n' '|')" = "$1" ]; }
expect 0 "R-10: an ok first stands, a red first takes the retry's ok, a soak red first keeps its line" merged_is "# live|ok one|ok two|not ok soak|# exit 1|"
printf '# live\nok one\nok one\nnot ok two\nnot ok soak\n# exit 1\n' > "$scratch/m5.tap"
printf '# live\nnot ok one\nok two # SKIP not measured: x\nok soak # SKIP y\n# exit 1\n' > "$scratch/m6.tap"
merged_strict() { [ "$(merge_reports "$scratch/checks-m.txt" "$scratch/m5.tap" "$scratch/m6.tap" | tr '\n' '|')" = "# live|not ok one|not ok two|not ok soak|# exit 1|" ]; }
printf '# live\nok one\nok two\nok soak # SKIP not measured: 12 of 30 dictations traced\n# exit 1\n' > "$scratch/m7.tap"
merged_unmeasured() { # <first> <retry> <wanted line>: of a check that a Mac could not measure at one of the two (#1630)
  echo live::one > "$scratch/checks-u.txt"
  echo "$1" > "$scratch/mu1.tap"
  echo "$2" > "$scratch/mu2.tap"
  [ "$(merge_reports "$scratch/checks-u.txt" "$scratch/mu1.tap" "$scratch/mu2.tap" | tr '\n' '|')" = "# live|$3|# exit 1|" ]
}
expect 0 "#1630: not measured, then red on the retry, is red" merged_unmeasured "ok one # SKIP not measured" "not ok one" "not ok one"
expect 0 "#1630: not measured on both tries is not green" merged_unmeasured "ok one # SKIP not measured" "ok one # SKIP not measured" "ok one # SKIP not measured"
merged_reason() { merge_reports "$scratch/checks-m.txt" "$scratch/m7.tap" "$scratch/m2.tap" | grep -qx "ok soak # SKIP not measured: 12 of 30 dictations traced"; }
expect 0 "AC-8b-1: a soak not measured at the first try keeps its own reason after the retry" merged_reason
expect 0 "R-10: a duplicated first ok is not taken, and a red first is not turned into a skip by the retry (review 1 of PR 962)" merged_strict
# Design 9: only a red check the retry can change starts the retry (review 2 of PR 962).
retry_is() { # <expected 0 retry, 1 none> <report lines (|)> <quarantined>
  printf '%s' "$2" | tr '|' '\n' > "$scratch/rt.tap"
  needs_retry "$scratch/checks-m.txt" "$scratch/rt.tap" "$3" > /dev/null 2>&1
  [ $? -eq "$1" ]
}
expect 0 "design 9: a red check the retry runs again starts the retry" retry_is 0 "# live|ok one|not ok two|ok soak|" ""
expect 0 "design 9: a red soak alone does not start the retry" retry_is 1 "# live|ok one|ok two|not ok soak|" ""
expect 0 "design 9: a soak not measured alone does not start the retry" retry_is 1 "# live|ok one|ok two|ok soak # SKIP x|" ""
expect 0 "design 9: a missing check starts the retry" retry_is 0 "# live|ok one|ok soak|" ""
expect 0 "R-10: a quarantined red check does not start the retry" retry_is 1 "# live|ok one|not ok two|ok soak|" "two"
# A hand start without the soak is judged without the three checks it leaves out; a night never.
judged_is() { [ "$(judged_quarantine "$1" "$2" | tr '\n' ' ' | sed 's/ *$//')" = "$3" ]; }
expect 0 "design 9.2: a hand start without the soak leaves its three checks out of the verdict" judged_is true "two" "two soak idle budgets"
expect 0 "design 9.2: with the soak, the verdict leaves out only the quarantine" judged_is false "two" "two"
printf '# live\nok one\nok two\nok soak\n# exit 0\n' > "$scratch/m3.tap"
printf '# live\nok one\nnot ok two\nok soak\n# exit 1\n' > "$scratch/m1b.tap"
merged_green() { [ "$(merge_reports "$scratch/checks-m.txt" "$scratch/m1b.tap" "$scratch/m3.tap" | tail -1)" = "# exit 0" ]; }
expect 0 "R-10: all ok after the retry ends '# exit 0'" merged_green
printf '# live\nok one\n# exit 1\n' > "$scratch/m4.tap"
merged_missing() { merge_reports "$scratch/checks-m.txt" "$scratch/m1.tap" "$scratch/m4.tap" | grep -qx "not ok two"; }
expect 0 "R-10: a check red first and missing on the retry keeps its red line" merged_missing
# Issue 1156: a hand start without the soak that needed the retry: its merged report leaves the
# three skips out of its exit line too, and only then.
printf 'live::one\nlive::soak\n' > "$scratch/checks-mn.txt"
printf '# live\nnot ok one\nok soak # SKIP not measured: not run (--no-soak)\n# exit 1\n' > "$scratch/mn1.tap"
printf '# live\nok one\nok soak # SKIP not measured: not run on the retry (design 9)\n# exit 0\n' > "$scratch/mn2.tap"
merged_no_soak() { [ "$(merge_reports "$scratch/checks-mn.txt" "$scratch/mn1.tap" "$scratch/mn2.tap" "$1" | tr '\n' '|')" = "$2" ]; }
expect 0 "issue 1156: a run without the soak, ok after the retry, ends its merged report '# exit 0'" merged_no_soak true "# live|ok one|ok soak # SKIP not measured: not run (--no-soak)|# exit 0|"
expect 0 "issue 1156: a night with the soak not measured ends its merged report '# exit 1'" merged_no_soak false "# live|ok one|ok soak # SKIP not measured: not run (--no-soak)|# exit 1|"
printf '# live\nnot ok one\nnot ok soak\n# exit 1\n' > "$scratch/mn1.tap"
expect 0 "issue 1156: a run without the soak whose soak says not ok ends its merged report '# exit 1'" merged_no_soak true "# live|ok one|not ok soak|# exit 1|"

# --- The night's word for the tracking issue: red, green, or unreliable (green only on retry) ---
printf 'live::one\nlive::two\n' > "$scratch/checks-n.txt"
night_is() { # <expected word> <final report lines (|)> <unreliable names (|)> <quarantined>
  printf '%s' "$2" | tr '|' '\n' > "$scratch/n.tap"
  printf '%s' "$3" | tr '|' '\n' > "$scratch/n.unr"
  [ "$(night_word "$scratch/checks-n.txt" "$scratch/n.tap" "$scratch/n.unr" "$4")" = "$1" ]
}
expect 0 "AC-32: every check ok at the first try is green" night_is green "# live|ok one|ok two|# exit 0|" "" ""
expect 0 "R-10: ok after the retry, with a check red first, is unreliable" night_is unreliable "# live|ok one|ok two|# exit 0|" "two|" ""
expect 0 "AC-32: a check red after the retry is red" night_is red "# live|ok one|not ok two|# exit 1|" "" ""
expect 0 "R-10: a quarantined check red is not a red night" night_is green "# live|ok one|not ok two|# exit 1|" "" "two"
expect 0 "AC-29: a check missing from the final report is red" night_is red "# live|ok one|# exit 1|" "" ""

# --- AC-32: live-report.sh opens, adds to or closes the one tracking issue (a stand-in gh) -----
cat > "$scratch/gh" <<'GH'
#!/bin/bash
echo "$*" >> "$GH_LOG"
case "$1 $2" in
  "issue list") case "$*" in *"--state all"*) cat "${GH_ALL:-/dev/null}" 2> /dev/null || echo "[]" ;; *) cat "$GH_OPEN" ;; esac ;;
esac
GH
chmod +x "$scratch/gh"
report_run() { # <night word, or "none" for no verdict> <open issues json>
  rm -rf "$scratch/rv" && mkdir -p "$scratch/rv"
  [ "$1" = none ] || { echo "$1" > "$scratch/rv/night.txt"; printf -- '- live::two: failed\n\n1 of 2 checks ok\n' > "$scratch/rv/body.md"; }
  echo "$2" > "$scratch/open.json"
  : > "$scratch/gh.log"
  GH="$scratch/gh" GH_LOG="$scratch/gh.log" GH_OPEN="$scratch/open.json" RUN_URL=https://example/run/1 \
    bash "$here/scripts/live-report.sh" "$scratch/rv" > /dev/null 2>&1
}
logged() { grep -qF -- "$1" "$scratch/gh.log"; }
# R-10: a check unreliable on a second night in seven days is said to be due for the quarantine,
# whether its first time is on the open issue or on one closed since (review 2 of PR 962).
flaky_run() { # <earlier issues json, --state all>
  rm -rf "$scratch/rv" && mkdir -p "$scratch/rv"
  echo unreliable > "$scratch/rv/night.txt"
  printf -- '- live::two: unreliable (red, then ok on the retry)\n\n2 of 2 checks ok\n' > "$scratch/rv/body.md"
  echo "$1" > "$scratch/all.json"
  echo "[]" > "$scratch/open.json"
  : > "$scratch/gh.log"
  GH="$scratch/gh" GH_LOG="$scratch/gh.log" GH_OPEN="$scratch/open.json" GH_ALL="$scratch/all.json" \
    LIVE_REPORT_NOW=2026-12-12T12:00:00Z RUN_URL=u bash "$here/scripts/live-report.sh" "$scratch/rv" > /dev/null 2>&1
}
due='- live::two: unreliable twice in 7 days: quarantine due (spec 671 R-10)'
twice_closed() { flaky_run '[{"number":5,"title":"Nightly rig is red","createdAt":"2026-12-09T04:00:00Z","body":"Green, but only on the retry. Run: u\n\n- live::two: unreliable (red, then ok on the retry)","comments":[]}]' && logged "$due"; }
expect 0 "R-10: a check unreliable again within 7 days, its first time on a closed issue, is due for the quarantine" twice_closed
twice_comment() { flaky_run '[{"number":5,"title":"Nightly rig is red","createdAt":"2026-12-01T04:00:00Z","body":"x","comments":[{"createdAt":"2026-12-10T04:00:00Z","body":"- live::two: unreliable (red, then ok on the retry)"}]}]' && logged "$due"; }
expect 0 "R-10: a first time in a comment within 7 days counts" twice_comment
once_old() { flaky_run '[{"number":5,"title":"Nightly rig is red","createdAt":"2026-12-01T04:00:00Z","body":"- live::two: unreliable (red, then ok on the retry)","comments":[]}]' && ! logged "quarantine due"; }
expect 0 "R-10: a first time older than 7 days does not count" once_old
other_check() { flaky_run '[{"number":5,"title":"Nightly rig is red","createdAt":"2026-12-10T04:00:00Z","body":"- live::one: unreliable (red, then ok on the retry)","comments":[]}]' && ! logged "quarantine due"; }
expect 0 "R-10: another check's unreliable night does not count" other_check
flaky_other_title() { flaky_run '[{"number":5,"title":"Something else","createdAt":"2026-12-10T04:00:00Z","body":"- live::two: unreliable (red, then ok on the retry)","comments":[]}]' && ! logged "quarantine due"; }
expect 0 "R-10: an issue with another title does not count" flaky_other_title
opened() { report_run red '[]' && logged 'issue create --title Nightly rig is red --label harness'; }
expect 0 "AC-32: a red night with no open issue opens one, titled and labelled" opened
added() { report_run red '[{"number":7,"title":"Nightly rig is red"}]' && logged 'issue comment 7' && ! logged 'issue create'; }
expect 0 "AC-32: a red night adds to the open issue, and opens no second one" added
closed() { report_run green '[{"number":7,"title":"Nightly rig is red"}]' && logged 'issue close 7'; }
expect 0 "AC-32: a green night closes the open issue" closed
quiet() { report_run green '[]' && ! logged 'issue create' && ! logged 'issue comment' && ! logged 'issue close'; }
expect 0 "AC-32: a green night with no open issue does nothing" quiet
other_title() { report_run green '[{"number":8,"title":"Nightly rig is red, again"}]' && ! logged 'issue close'; }
expect 0 "AC-32: only the issue with exactly that title is the tracking issue" other_title
no_verdict() { report_run none '[]' && logged 'issue create'; }
expect 0 "AC-32: a run that left no verdict is a red night" no_verdict
flaky_open() { report_run unreliable '[]' && logged 'issue create'; }
expect 0 "R-10: a night green only on the retry opens the issue to list it" flaky_open
links_run() { report_run red '[]' && logged 'https://example/run/1'; }
expect 0 "AC-32: the issue links the run" links_run
title_shared() { grep -qx 'live.yml Nightly rig is red' "$here/scripts/nightly-jobs.txt" && grep -q '^title="Nightly rig is red"$' "$here/scripts/live-report.sh"; }
expect 0 "AC-32: R-3 reads the title live-report.sh writes (scripts/nightly-jobs.txt)" title_shared

# --- The red nights of 21 December 2026: where each real click lands (window_at, desktop_prompt,
# fixture_frame, read by logged_gesture and live_after_check in scripts/rig-live.sh) -------------
# A window list as `rig-windows list` prints it, front to back: the fixture's window first, then a
# floating window off screen, then Finder's desktop window under everything.
printf '%s\n' \
  "$(printf '30\t7339\tfixture\t0\t1\t92\t100\t600\t232\tRig live fixture')" \
  "$(printf '31\t9\thidden\t0\t0\t0\t0\t1024\t768\tOff')" \
  "$(printf '12\t350\tFinder\t0\t1\t0\t0\t1024\t768\t')" > "$scratch/list.tsv"
at_fixture() { [ "$(window_at "$scratch/list.tsv" 100 120)" = "fixture (7339) layer 0 'Rig live fixture'" ]; }
expect 0 "21 Dec: a click on the fixture names the fixture's window, the first that holds it" at_fixture
at_desktop() { [ "$(window_at "$scratch/list.tsv" 900 700)" = "Finder (350) layer 0 ''" ]; }
expect 0 "21 Dec: a click on the wallpaper names the desktop's window; one off screen never counts" at_desktop
at_edge() { [ "$(window_at "$scratch/list.tsv" 692 120)" = "Finder (350) layer 0 ''" ]; }
expect 0 "21 Dec: a window's right edge is outside it" at_edge
at_none() { [ "$(window_at "$scratch/list.tsv" 2000 10)" = none ]; }
expect 0 "21 Dec: a point no window holds is none" at_none
at_unknown() { [ "$(window_at "$scratch/list.tsv" "" 10)" = unknown ] && [ "$(window_at "$scratch/list.tsv" 1a 10)" = unknown ]; }
expect 0 "21 Dec: a point that is not two numbers is unknown" at_unknown
at_half() { [ "$(window_at "$scratch/list.tsv" 100.5 120.5)" = "fixture (7339) layer 0 'Rig live fixture'" ]; }
expect 0 "21 Dec: a half point (Hyper's centre) is placed, not unknown" at_half
at_below() { [ "$(window_at "$scratch/list.tsv" 100 400)" = "Finder (350) layer 0 ''" ]; }
expect 0 "21 Dec: a point within a window's width but below it is outside it" at_below
printf '108\t23673\tWindowManagerShowDesktopEducati\t0\t0\t12\t40\t392\t148\t\n' >> "$scratch/list.tsv"
printf '109\t5\tNot WindowManagerShowDesktopEducati\t0\t1\t0\t0\t9\t9\t\n' >> "$scratch/list.tsv"
prompt_down() { [ "$(desktop_prompt "$scratch/list.tsv")" = down ]; }
expect 0 "21 Dec: an education window off screen, or another owner naming it, is not the prompt" prompt_down
printf '107\t23673\tWindowManagerShowDesktopEducati\t0\t1\t12\t40\t392\t148\t\n' >> "$scratch/list.tsv"
prompt_up() { [ "$(desktop_prompt "$scratch/list.tsv")" = up ]; }
expect 0 "21 Dec: the education window on screen, the prompt is up" prompt_up

# --- #1244: the fixture is raised only once Home has come to the front (home_settled) --------------
# Lists as `rig-windows list` prints them: Home (pid 77) over the fixture's field at 500 344, and
# the fixture over Home, as it was on the night of 22 December 2026 before Home came up.
fixture_line=$(printf '29\t7235\tfixture\t0\t1\t200\t236\t600\t232\tRig live fixture')
home_line=$(printf '40\t77\thyperme\t0\t1\t304\t40\t720\t480\tHyperMe')
printf '%s\n' "$home_line" "$fixture_line" > "$scratch/home-over.tsv"
printf '%s\n' "$fixture_line" "$home_line" > "$scratch/fixture-over.tsv"
printf '41\t77\thyperme\t25\t1\t440\t328\t120\t32\t\n%s\n' "$fixture_line" > "$scratch/pill-over.tsv"
expect 0 "#1244: Home over the field in both looks, its app in front, has settled" home_settled "$scratch/home-over.tsv" "$scratch/home-over.tsv" 77 77 500 344
expect 1 "#1244: Home that comes up after the first look has not settled" home_settled "$scratch/fixture-over.tsv" "$scratch/home-over.tsv" 77 77 500 344
expect 1 "#1244: the fixture over Home in the second look is not settled" home_settled "$scratch/home-over.tsv" "$scratch/fixture-over.tsv" 77 77 500 344
expect 1 "#1244: Home drawn over the field with the fixture still the front app is not settled" home_settled "$scratch/home-over.tsv" "$scratch/home-over.tsv" 77 7235 500 344
expect 1 "#1244: the app's pill over the field is not Home" home_settled "$scratch/pill-over.tsv" "$scratch/pill-over.tsv" 77 77 500 344
expect 1 "#1244: no window list, no pid or no front app is not settled" home_settled "$scratch/none.tsv" "$scratch/none.tsv" "" "" 500 344
home_waited() {
  awk '/^  if dock_why=\$\(open_correction\); then$/ { opened = NR }
    /^    until_n 10 home_up / && opened { waited = NR }
    /^    dock_open=\$\(home_came_back dock\)$/ { found = waited && waited > opened }
    END { exit !found }' "$here/scripts/rig-live.sh"
}
expect 0 "#1244: rig-live.sh waits for Home after opening the correction and before the first Dock click" home_waited
frame_of() { [ "$(fixture_frame "$scratch/list.tsv")" = "92,100 600x232" ] && [ "$(fixture_frame "$scratch/none.tsv")" = none ]; }
expect 0 "21 Dec: the fixture's frame, or none with no list" frame_of

# --- Spec 1049 slice 6 (AC-5, AC-6, AC-6a, R-8, 5.3): run 1's drag and run 2h's verdicts ----------

# AC-6 in full: Rust's notes (`GET /rig/panel-log`, rig.rs) say one `placed` per hop with the new
# side, Hyper's side following each, and nothing moved after the drop. The notes from just before
# the click that opened the panel, as rig-live.sh keeps them.
n_placed() { printf '{"at":%s,"what":"placed","side":"%s","dragging":%s}' "$1" "$2" "$3"; }
n_hyper() { printf '{"at":%s,"what":"hyper_side","open":true,"side":"%s"}' "$1" "$2"; }
drag_log_case() { # <want status> <hops> <notes, comma-separated; `x` for an unreadable log>
  local got=0
  if [ "$3" = x ]; then echo 'no such route' > "$scratch/drag-log.json"; else echo "[$3]" > "$scratch/drag-log.json"; fi
  drag_log_verdict "$scratch/drag-log.json" "$2" > "$scratch/drag-log.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
opened="$(n_placed 1 up_left false),$(n_hyper 2 up_left)"
hopped="$(n_placed 5 up_right true),$(n_hyper 6 up_right)"
dropped='{"at":9,"what":"drag_ended"}'
expect 0 "AC-6: one placed with the new side for the one hop, Hyper turned to it, nothing after the drop, is green" \
  drag_log_case 0 1 "$opened,$hopped,$dropped"
expect 0 "AC-6: no placed during the drag (today's app) is red" drag_log_case 1 1 "$opened,$dropped"
expect 0 "AC-6: two placed for one hop is red" drag_log_case 1 1 "$opened,$hopped,$(n_placed 7 up_left true),$(n_hyper 8 up_left),$dropped"
expect 0 "AC-6: a placed during the drag on the side it had, and no hop, is red" drag_log_case 1 1 "$opened,$(n_placed 5 up_left true),$(n_hyper 6 up_left),$dropped"
expect 0 "Q-3: the drop's own placed, on the side it has, noted before the drop or after it, is green" \
  drag_log_case 0 1 "$opened,$hopped,$(n_placed 8 up_right true),$dropped,$(n_placed 10 up_right false)"
expect 0 "AC-6: a second placed on the side it has during the drag is red" \
  drag_log_case 1 1 "$opened,$(n_placed 4 up_left true),$hopped,$(n_placed 8 up_right true),$dropped"
expect 0 "AC-6: Hyper's side not following the hop is red" drag_log_case 1 1 "$opened,$(n_placed 5 up_right true),$(n_hyper 6 up_left),$dropped"
expect 0 "Q-3: the side changed after the drop is red" drag_log_case 1 1 "$opened,$hopped,$dropped,$(n_placed 10 up_left false)"
expect 0 "AC-6: no drop in the notes is red" drag_log_case 1 1 "$opened,$hopped"
expect 0 "AC-6: an unreadable log is red, never green" drag_log_case 1 1 x
full_case() { # <want status> <samples mode> <notes>
  local got=0
  drag_samples "$2" "$scratch/full.tsv"
  echo "[$3]" > "$scratch/full.json"
  drag_full_verdict "$scratch/full.tsv" "$scratch/full.json" > "$scratch/full.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "AC-6: frames that hop once and notes of that hop are green" full_case 0 hop "$opened,$hopped,$dropped"
expect 0 "AC-6: frames that hop once with no placed in the notes are red" full_case 1 hop "$opened,$dropped"
expect 0 "AC-6: notes of a hop the frames never show are red" full_case 1 follow "$opened,$hopped,$dropped"
expect 0 "AC-6: a drag that never moved Hyper is not measured, whatever the notes say" full_case 3 still "$opened,$hopped,$dropped"

# AC-6a (5.2, "Hyper moved without a drag"): Reset position with the panel below Hyper at the top
# of the screen. <folder>/frames.tsv is the sampler's file with its clock (`# clock <Unix ms>` at
# 0 ms); Hyper glides from y 100 to 800 in 11 frames (183.7 ms) on a 1512 by 884 usable area at
# y 33, the panel 8 pt below it and so past the area's bottom, until Rust's place puts it above.
# <folder>/log.json holds the notes from just before Reset position.
reset_case() { # <want status> <mode>
  local d="$scratch/reset-$2" got=0 at=1000210
  rm -rf "$d"
  mkdir -p "$d"
  echo below > "$d/before.txt"
  # The glide's last step is seen in frame 11 (183.7 ms); without frames 7 to 10, Hyper is seen on
  # its way at 100.2 ms and then at rest.
  case "$2" in early) at=1000100 ;; gapearly) at=1000060 ;; gap) at=1000150 ;; above) echo above > "$d/before.txt" ;; esac
  [ "$2" = nofolder ] && rm -rf "$d"
  if [ -d "$d" ]; then
    awk -v mode="$2" -v at="$at" 'BEGIN {
      OFS = "\t"
      if (mode != "noclock") print "# clock 1000000"
      print "# usable 0 33 1512 884"
      for (i = 0; i < 60; i++) {
        if (mode ~ /^gap/ && i >= 7 && i <= 10) continue
        t = i * 16.7
        hy = (mode == "still" || i >= 11) ? 800 : 100 + 70 * i
        if (mode == "still") hy = 100
        above = (mode != "none" && mode != "outside" && 1000000 + t >= at + 50)
        py = above ? hy - 528 : hy + 104
        print sprintf("%.1f", t), 708, hy, 96, 96, 546, py, 420, 520
      }
    }' > "$d/frames.tsv"
    case "$2" in
      none) echo '[]' > "$d/log.json" ;;
      twice) printf '[{"at":%s,"what":"place","x":546,"y":272,"w":420,"h":520,"hop":true},{"at":1000400,"what":"place","x":546,"y":272,"w":420,"h":520,"hop":false}]\n' "$at" > "$d/log.json" ;;
      unread) echo 'Not Found' > "$d/log.json" ;;
      *) printf '[{"at":%s,"what":"place","x":546,"y":272,"w":420,"h":520,"hop":true}]\n' "$at" > "$d/log.json" ;;
    esac
  fi
  reset_verdict "$d" > "$scratch/reset.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "AC-6a: placed once, after the glide, and inside the usable area from then on, is green" reset_case 0 good
expect 0 "AC-6a: no place after the glide (today's app), the panel left past the bottom, is red" reset_case 1 none
expect 0 "AC-6a: placed twice after one glide is red" reset_case 1 twice
expect 0 "AC-6a: placed before the glide ended is red" reset_case 1 early
expect 0 "#1604: placed after the glide, with frames missing before its end, is green" reset_case 0 gapgood
expect 0 "#1604: placed where frames are missing, so before or after the glide's end, is not measured" reset_case 3 gap
expect 0 "#1604: placed while a later frame still shows Hyper on its way is red, frames missing or not" reset_case 1 gapearly
expect 0 "AC-6a: placed once but still outside the usable area is red" reset_case 1 outside
expect 0 "AC-6a: an unreadable log is red" reset_case 1 unread
expect 0 "AC-6a: frames without the sampler's clock are not measured" reset_case 3 noclock
expect 0 "AC-6a: Hyper that never glided is not measured" reset_case 3 still
expect 0 "AC-6a: a panel that lay above Hyper before it had nothing to hop: not measured" reset_case 3 above
expect 0 "AC-6a: no folder (no panel opened) is not measured" reset_case 3 nofolder
# Whether the scene makes another round: only for frames the Mac did not draw as the glide ended. A
# Reset position that did nothing, or a click that opened no panel, stays not measured.
reset_round() { # <mode, already made by reset_case>
  local why got=0
  why=$(reset_verdict "$scratch/reset-$1") || got=$?
  reset_again "$got" "$why"
}
expect 0 "#1604: no frame as the glide ended makes another round" reset_round gap
for mode in good early still above noclock nofolder; do
  expect 1 "#1604: no other round after the case '$mode'" reset_round "$mode"
done
# The scene's own lines after a round, run on the cases above: how many rounds it makes.
# shellcheck disable=SC2016 # the scene's own text, and a line for the file
sed -n '/d="\$panel6\/reset"$/,/d="\$panel6\/fade"$/p' "$root/scripts/rig-live.sh" > "$scratch/reset-scene.sh"
{
  grep -x '    for round in 1 2 3; do' "$scratch/reset-scene.sh"
  # shellcheck disable=SC2016 # as above
  echo '      rounds=$round'
  sed -n '/^      got=0$/,/^    done$/p' "$scratch/reset-scene.sh"
} > "$scratch/reset-loop.sh"
reset_rounds() { # <want rounds> <mode, already made by reset_case>
  # shellcheck disable=SC2034,SC2329 # both used by the lines read from the scene
  (
    d="$scratch/reset-$2" rounds=0
    say() { :; }
    # shellcheck source=/dev/null
    . "$scratch/reset-loop.sh"
    [ "$rounds" = "$1" ]
  )
}
expect 0 "#1604: a green Reset position is made once" reset_rounds 1 good
expect 0 "#1604: a red one is made once, and stays red" reset_rounds 1 early
expect 0 "#1604: one that did nothing is made once" reset_rounds 1 still
expect 0 "#1604: one with no frame as the glide ended is made three times at most" reset_rounds 3 gap

# R-8 (5.2): the idle close waits for the pointer resting on the panel and for a drag, and counts
# from the drop. <folder>: opened.jsonl (the panel opened), rest-open (still open after the pointer
# rested on it for twice the quiet time), left-gone (closed within the quiet time and one look
# after the pointer left), drag-open (open at the drop of a drag longer than the quiet time), and
# log.json, the notes from before that drag: its drop, then the close.
idle_case() { # <want status> <mode>
  local d="$scratch/idle-$2" got=0 closed=15100
  rm -rf "$d"
  mkdir -p "$d"
  echo '{"depth":0,"role":"AXWindow","title":"Quick panel","frame":[546,272,420,520]}' > "$d/opened.jsonl"
  echo yes > "$d/rest-open"
  echo yes > "$d/left-gone"
  echo yes > "$d/drag-open"
  case "$2" in early) closed=11000 ;; esac
  printf '[{"at":5000,"what":"drag_ended"},{"at":%s,"what":"closed"}]\n' "$closed" > "$d/log.json"
  case "$2" in
    nodrop) printf '[{"at":%s,"what":"closed"}]\n' "$closed" > "$d/log.json" ;;
    noclose) echo '[{"at":5000,"what":"drag_ended"}]' > "$d/log.json" ;;
    rest) rm "$d/rest-open" ;;
    leave) rm "$d/left-gone" ;;
    drag) rm "$d/drag-open" ;;
    unopened) rm "$d/opened.jsonl" ;;
  esac
  idle_pointer_verdict "$d" 10000 > "$scratch/idle.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "R-8: open while the pointer rests and during the drag, closed a quiet time after the drop, is green" idle_case 0 good
expect 0 "R-8: closed 6 s after the drop with a quiet time of 10 s (not counted from the drop) is red" idle_case 1 early
expect 0 "R-8: no drop in the notes (today's app) is red" idle_case 1 nodrop
expect 0 "R-8: no close after the drop in the notes is red" idle_case 1 noclose
expect 0 "R-8: closed while the pointer rested on it is red" idle_case 1 rest
expect 0 "R-26: still open long after the pointer left is red" idle_case 1 leave
expect 0 "R-8: closed during the drag is red" idle_case 1 drag
expect 0 "R-8: a panel that never opened is not measured" idle_case 3 unopened

# 5.3 (R-38 to R-40): the grip, dragged 40 pt toward Hyper and double-clicked. Hyper's centre at
# 960 1000; the panel up and to its left, its corner nearest Hyper at 952 952, the grip at the far
# corner. Trees: opened, resized (after the drag), reopened (closed and opened again), reset
# (after the double-click), and Hyper dragged right to 1300 at a margin of 1452, the panel slid
# there, before (slid) and after (slid-resized) the same drag of its grip.
slid_grip() { # <folder> <resized x y w h>
  echo "1300 1000" > "$1/slid-hyper.txt"
  win 1032 432 420 520 > "$1/slid.jsonl"
  win "$2" "$3" "$4" "$5" > "$1/slid-resized.jsonl"
}
win() { printf '{"depth":0,"role":"AXWindow","title":"Quick panel","frame":[%s,%s,%s,%s]}\n' "$@"; }
# The fixture's state before the panel opened, and after a letter typed once the grip was dragged
# and once it was double-clicked: in front and key, a letter longer each time (R-42).
grip_keys() { # <folder>
  echo "state before-1 active=1 key=1 sel=4,0 text=4" > "$1/before.state"
  echo "state dragged-1 active=1 key=1 sel=5,0 text=5" > "$1/dragged.state"
  echo "state doubled-1 active=1 key=1 sel=6,0 text=6" > "$1/doubled.state"
}
grip_case() { # <want status> <mode>
  local d="$scratch/grip-$2" got=0
  rm -rf "$d"
  mkdir -p "$d"
  echo "960 1000" > "$d/hyper.txt"
  win 532 432 420 520 > "$d/opened.jsonl"
  win 572 472 380 480 > "$d/resized.jsonl"
  win 572 472 380 480 > "$d/reopened.jsonl"
  win 532 432 420 520 > "$d/reset.jsonl"
  slid_grip "$d" 1072 472 380 480
  grip_keys "$d"
  case "$2" in
    stolen) echo "state dragged-1 active=1 key=0 sel=4,0 text=4" > "$d/dragged.state" ;;
    stolen2) echo "state doubled-1 active=1 key=0 sel=5,0 text=5" > "$d/doubled.state" ;;
    swallowed) echo "state dragged-1 active=1 key=1 sel=4,0 text=4" > "$d/dragged.state" ;;
    nostate) rm "$d/doubled.state" ;;
    nobefore) rm "$d/before.state" ;;
    notkey) echo "state before-1 active=0 key=0 sel=4,0 text=4" > "$d/before.state" ;;
    twice) slid_grip "$d" 1092 472 360 480 ;;
    centred) echo "1242 1000" > "$d/slid-hyper.txt"; win 1062 472 360 480 > "$d/slid-resized.jsonl" ;;
    noslid) rm "$d/slid-resized.jsonl" ;;
    unchanged) cp "$d/opened.jsonl" "$d/resized.jsonl" ;;
    corner) win 552 452 380 480 > "$d/resized.jsonl" ;;
    forgotten) win 532 432 420 520 > "$d/reopened.jsonl" ;;
    noreset) cp "$d/reopened.jsonl" "$d/reset.jsonl" ;;
    noresized) rm "$d/resized.jsonl" ;;
    unopened) rm "$d/opened.jsonl" ;;
  esac
  grip_verdict "$d" > "$scratch/grip.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "5.3: 40 pt smaller with the corner beside Hyper still, kept on reopening, 420 by 520 after a double-click, is green" grip_case 0 good
expect 0 "5.3: a drag on the grip that changed nothing (today's app) is red" grip_case 1 unchanged
expect 0 "R-38: the corner beside Hyper moved by the resize is red" grip_case 1 corner
expect 0 "R-40: the size forgotten on reopening is red" grip_case 1 forgotten
expect 0 "5.3: a double-click that did not return to 420 by 520 is red" grip_case 1 noreset
expect 0 "5.3: no tree after the drag is red" grip_case 1 noresized
expect 0 "R-38: after a slide, the move across counted twice as if still centred is red" grip_case 1 twice
expect 0 "R-38: a panel still centred over Hyper after its drag, so no slide was tested, is red" grip_case 1 centred
expect 0 "5.3: no tree of the grip's drag after a slide is red" grip_case 1 noslid
expect 0 "5.3: a panel that never opened is not measured" grip_case 3 unopened
expect 0 "R-42: the keyboard taken by the grip's drag is red" grip_case 1 stolen
expect 0 "R-42: the keyboard taken by the grip's double-click is red" grip_case 1 stolen2
expect 0 "R-42: a letter that did not reach the app in front after the grip's drag is red" grip_case 1 swallowed
expect 0 "R-42: no state of the app in front after the double-click is red" grip_case 1 nostate
expect 0 "R-42: no state of the app in front before the panel opened is red" grip_case 1 nobefore
expect 0 "R-42: an app in front that did not have the keyboard before the panel opened is red" grip_case 1 notkey
# A letter needs a moment to land: each is followed by a second before the state is asked for.
letters_wait() { awk '/^# --- Run 2h/ { on = 1 } on && k && !/^ *sleep 1$/ { bad = 1 } { k = 0 } on && /key a hid/ { k = 1; n++ } END { exit !(n == 2 && !bad) }' "$here/scripts/rig-live.sh"; }
expect 0 "R-42: run 2h waits a second after each letter it types" letters_wait
# The bottom centre (a fresh data folder): the panel centred above Hyper, whose centre is at
# 960 1000. The grip is top left; 40 pt right and down shrinks it 80 across (to the minimum, 360)
# and 40 down, its middle and its bottom edge where they were.
centred_case() { # <want status> <resized x y w h>
  local d="$scratch/grip-centred" got=0
  rm -rf "$d"
  mkdir -p "$d"
  echo "960 1000" > "$d/hyper.txt"
  win 750 432 420 520 > "$d/opened.jsonl"
  win "$2" "$3" "$4" "$5" > "$d/resized.jsonl"
  win "$2" "$3" "$4" "$5" > "$d/reopened.jsonl"
  win 750 432 420 520 > "$d/reset.jsonl"
  slid_grip "$d" 1072 472 380 480
  grip_keys "$d"
  grip_verdict "$d" > "$scratch/grip.out" 2>&1 || got=$?
  [ "$got" = "$1" ]
}
expect 0 "R-38: centred over Hyper, evenly smaller to the minimum with its middle and bottom edge still, is green" centred_case 0 780 472 360 480
expect 0 "R-38: centred over Hyper, a corner kept as beside it is red" centred_case 1 790 472 380 480
expect 0 "R-38: centred over Hyper, its bottom edge moved is red" centred_case 1 780 462 360 480
centred_grip() { [ "$(grip_point "$scratch/grip-centred/opened.jsonl" "960 1000")" = "756 438" ]; }
expect 0 "5.3: centred over Hyper, the grip is looked for top left, as Swift draws it" centred_grip
far_corner() { [ "$(grip_point "$scratch/grip-good/opened.jsonl" "960 1000")" = "538 438" ]; }
expect 0 "5.3: the grip is looked for in the corner farthest from Hyper, 6 pt inside" far_corner
by_id() {
  { win 532 432 420 520; echo '{"depth":3,"id":"grip","frame":[934,934,16,16]}'; } > "$scratch/grip-id.jsonl"
  [ "$(grip_point "$scratch/grip-id.jsonl" "960 1000")" = "942 942" ]
}
expect 0 "5.3: the grip's own element, when the panel names one, is where the pointer goes" by_id
toward_hyper() { [ "$(toward "538 438" "960 1000" 40)" = "578 478" ] && [ "$(toward "1400 438" "960 1000" 40)" = "1360 478" ]; }
expect 0 "5.3: the grip's drag goes 40 pt toward Hyper on each axis" toward_hyper

# #1239 AC-6: on the runner's usable area, the panel made very tall then very wide and dropped.
hop_case() { # <want status> <name> <shell that breaks the folder>
  local d="$scratch/hop" got=0
  rm -rf "$d"
  mkdir -p "$d"
  win 302 80 420 520 | tee "$d/tall-opened.jsonl" > "$d/wide-opened.jsonl"
  win 302 43 420 549 > "$d/tall-made.jsonl"
  echo "512 150" > "$d/tall-hyper.txt"
  win 302 206 420 490 > "$d/tall-dropped.jsonl"
  win 12 176 862 520 > "$d/wide-made.jsonl"
  echo "250 648" > "$d/wide-hyper.txt"
  win 306 176 706 520 > "$d/wide-dropped.jsonl"
  printf '# usable 0 31 1024 677\n' | tee "$d/tall-frames.tsv" > "$d/wide-frames.tsv"
  if [ -n "${3:-}" ]; then (cd "$d" && eval "$3"); fi
  hop_verdict "$d" > "$scratch/hop.out" 2>&1 || got=$?
  [ "$got" = "$1" ] && { [ -z "$2" ] || grep -qF "$2" "$scratch/hop.out"; }
}
expect 0 "#1239: both dropped on the other side, usable and inside the margin, is green" hop_case 0 ""
expect 0 "#1239: a very tall panel left a strip above Hyper is red" hop_case 1 "tall: dropped, the panel is 420 by 51" "win 302 43 420 51 > tall-dropped.jsonl"
expect 0 "#1239: a very wide panel left where it was, off the screen, is red" hop_case 1 "wide: dropped at -668 176 862 520, the panel passes the margin" "win -668 176 862 520 > wide-dropped.jsonl"
expect 0 "#1239: usable but over the old side is red" hop_case 1 "not on the other side" "win 80 206 420 490 > wide-dropped.jsonl"
expect 0 "#1239: no panel after the drop is red" hop_case 1 "tall: no panel read after the drop" "rm tall-dropped.jsonl"
expect 0 "#1239: the grip's drag that made no panel to read is red" hop_case 1 "wide: no panel read after the grip" "rm wide-made.jsonl"
expect 0 "#1239: a panel the other side holds whole is not measured" hop_case 3 "was made 420 pt" "win 12 176 420 520 > wide-made.jsonl"
expect 0 "#1239: Hyper dropped where the old side is still usable is not measured" hop_case 3 "still has" "echo '512 560' > tall-hyper.txt"
expect 0 "#1239: a red one beside one not measured is red" hop_case 1 "tall: dropped" "win 302 43 420 51 > tall-dropped.jsonl; rm wide-frames.tsv"
expect 0 "#1239: a panel that never opened is not measured" hop_case 3 "never opened" "rm tall-opened.jsonl wide-opened.jsonl"
expect 0 "#1239: a panel that did not open for the wide one is not measured, not red" hop_case 3 "wide: not measured: the panel never opened" "rm wide-*"
expect 0 "#1239: a panel that touches Hyper, without the 8 pt gap, is red" hop_case 1 "not on the other side" "win 302 198 420 490 > tall-dropped.jsonl"

# --- #1243: the panel fades out (fade_verdict) ---
fade_case() { # <want status> <words> <last frame with the panel, ms> [shell that breaks the folder]
  local d="$scratch/fade" got=0
  rm -rf "$d"
  mkdir -p "$d"
  awk -v last="$3" 'BEGIN {
    print "# usable 0 31 1024 677\n# clock 1000000"
    for (t = 0; t <= 3000; t += 16) print t "\t464\t600\t96\t96\t" (t <= last ? "302\t80\t420\t520" : "-\t-\t-\t-")
    print "# cost samples=188"
  }' > "$d/frames.tsv"
  echo '[{"what":"placed","at":1000100},{"what":"closed","at":1001000}]' > "$d/log.json"
  if [ -n "${4:-}" ]; then (cd "$d" && eval "$4"); fi
  fade_verdict "$d" > "$scratch/fade.out" 2>&1 || got=$?
  [ "$got" = "$1" ] && grep -qF "$2" "$scratch/fade.out"
}
expect 0 "#1243: a panel gone 136 ms after its close is green" fade_case 0 "for 136 ms" 1140
expect 0 "#1243: a panel gone at once is red" fade_case 1 "it did not fade" 1010
expect 0 "#1243: a panel that lingers is red" fade_case 1 "over 500" 1700
expect 0 "#1243: a panel that never left is red" fade_case 1 "still on screen" 3000
expect 0 "#1243: a fade with no samples as it ends is not measured, not red" fade_case 3 "no frame from" 1140 "awk -F'\\t' '/^#/ || \$1 < 1060 || \$1 > 1150' frames.tsv > f; mv f frames.tsv"
expect 0 "#1243: a click so late that the sampling ends in the fade is not measured" fade_case 3 "the frames end" 1070 "awk -F'\\t' '/^#/ || \$1 < 1070' frames.tsv > f; mv f frames.tsv"
expect 0 "#1243: a click that closed nothing is red" fade_case 1 "did not close" 3000 "echo '[]' > log.json"
expect 0 "#1243: a panel in no frame is not measured" fade_case 3 "in none" -1
expect 0 "#1243: no frames is not measured" fade_case 3 "never opened" 1140 "rm frames.tsv"
expect 0 "#1243: frames with no clock are not measured" fade_case 3 "no clock" 1140 "grep -v clock frames.tsv > f; mv f frames.tsv"

# Live run 51259004857: both tries posted the calendar flick and the page saw no wheel event. The
# morning card can lie over Home's middle: run 2f dismisses it before each flick, and names any
# window that is not Home under the flick's point.
printf '%s\n' \
  "$(printf '40\t77\thyperme\t25\t1\t332\t394\t360\t198\tTauri App')" \
  "$(printf '41\t77\thyperme\t0\t1\t150\t40\t720\t480\tHyperMe')" > "$scratch/flick.tsv"
expect 0 "#1191: Home under the flick's point" flick_on_home "$scratch/flick.tsv" 77 614 300
expect 1 "#1191: the app's own card over Home is not Home" flick_on_home "$scratch/flick.tsv" 77 614 420
expect 1 "#1191: another app's window is not Home" flick_on_home "$scratch/flick.tsv" 78 614 300
expect 1 "#1191: no window list is not Home" flick_on_home "$scratch/none.tsv" 77 614 300
# The real flick_record, with the page, the driver and the gesture as stand-ins: the order of what
# it did, and what it said.
# shellcheck disable=SC1091,SC2034,SC2329 # the sourced flick_record reads and calls them
flick_order() { # <what page_has answers> <window list> [points]
  sed -n '/^flick_record()/,/^}/p' "$here/scripts/rig-live.sh" > flick-record.sh
  ( . ./flick-record.sh
    pid=77 gesture=gesture_stub; rm -f order.txt
    card=$1; page_has() { return "$card"; }
    clear_pill() { echo dismiss >> order.txt; }
    sleep() { :; }
    until_n() { shift; "$@"; }
    card_gone() { echo gone >> order.txt; }
    flick_point() { echo "614 420"; }
    rw() { cat "$list"; }; list=$2
    js() { echo page >> order.txt; echo '"{}"'; }
    gesture_stub() { echo flick >> order.txt; echo "$*" > flick-args.txt; echo "posted 1"; }
    say() { echo "$*" >> order.txt; }
    flick_record recorder .grid "${3:-60}" flick-out.json )
  cat order.txt
}
flick_dismisses() { [ "$(flick_order 0 "$scratch/flick.tsv" | grep -E '^(dismiss|gone|flick)$' | tr '\n' ' ')" = "dismiss gone flick " ]; }
expect 0 "#1191: the morning card is dismissed before the flick" flick_dismisses
flick_leaves() { ! flick_order 1 "$scratch/flick.tsv" | grep -q '^dismiss$'; }
expect 0 "#1191: with no morning card nothing is dismissed" flick_leaves
flick_names() { flick_order 1 "$scratch/flick.tsv" | grep -qF "under the flick on .grid at 614 420 is hyperme (77) layer 25 'Tauri App', not Home"; }
expect 0 "#1191: a window over the flick's point is named" flick_names

# From 17:00 the calendar's window ends at 24:00, where a flick down moves nothing; before 04:00
# it starts at 00:00, where a flick up moves nothing. The flick goes where three hours are left.
flick_way() { [ "$(calendar_flick_points "$1" 10)" = "$2" ]; }
every_hour_has_room() {
  local hour start
  for hour in $(seq 0 23); do
    start=$((hour - 3)); [ "$start" -lt 0 ] && start=0; [ "$start" -gt 14 ] && start=14
    if [ "$(calendar_flick_points "$start" 10)" -gt 0 ]; then
      [ $((24 - 10 - start)) -ge 3 ] || return 1
    else
      [ "$start" -ge 3 ] || return 1
    fi
  done
}
expect 0 "#1191: a window at the day's start is flicked later" flick_way 0 60
expect 0 "#1191: a window at the day's end is flicked earlier" flick_way 14 -60
expect 0 "#1191: at any hour the flick has three hours to move" every_hour_has_room
expect 0 "#1191: with no start read the flick goes later" flick_way "" 60
# shellcheck disable=SC2016 # the script's own text
calendar_way_used() { grep -qF 'flick_record "$calendar_recorder" .grid "$(calendar_flick_points $calendar_window)" "$flick_cal"' "$here/scripts/rig-live.sh"; }
expect 0 "#1191: rig-live.sh flicks the calendar the way there is room" calendar_way_used

# #1244, live run 51259004857: the window list had no order (every kept list of three runs), and
# window_at read it as front to back: "Home over the fixture" was read off chance. The list is
# front to back now (scripts/rig-windows.swift), which puts the Dock's own full-screen window and
# the pointer's over every app's, though a click there reaches the app's (but on the Dock's tiles).
printf '%s\n' \
  "$(printf '3\t160\tWindow Server\t2147483630\t1\t496\t340\t28\t40\tCursor')" \
  "$(printf '6\t325\tDock\t20\t1\t0\t0\t1024\t768\tDock')" \
  "$(printf '30\t9\tfixture\t0\t1\t200\t236\t600\t232\tRig live fixture')" \
  "$(printf '75\t77\thyperme\t0\t1\t304\t40\t720\t480\tHyperMe')" > "$scratch/ordered.tsv"
through_the_dock() { [ "$(window_at "$scratch/ordered.tsv" 500 344)" = "fixture (9) layer 0 'Rig live fixture'" ]; }
expect 0 "#1244: a click passes the pointer's window and the Dock's full-screen one" through_the_dock
# #1364: Home came up between the two answers: it holds the point, and nothing says it is behind.
{ grep -v HyperMe "$scratch/ordered.tsv"; printf '75\t77\thyperme\t0\t?\t304\t40\t720\t480\tHyperMe\n'; } > "$scratch/untold.tsv"
nothing_told() { [ "$(window_at "$scratch/untold.tsv" "$1" 344)" = "$2" ]; }
expect 0 "#1364: under a window that came or went nothing is told" nothing_told 500 unknown
expect 0 "#1364: beside it the window there is" nothing_told 250 "fixture (9) layer 0 'Rig live fixture'"
expect 0 "#1244: a front to back list is in order" windows_in_order "$scratch/ordered.tsv"
# The red retry's own lines: Hyper (19) and the pill (25) after two windows at 0.
printf '%s\n' \
  "$(printf '206\t77\thyperme\t0\t1\t304\t40\t720\t480\tHyperMe')" \
  "$(printf '162\t9\tfixture\t0\t1\t200\t236\t600\t232\tRig live fixture')" \
  "$(printf '205\t77\thyperme\t19\t1\t102\t600\t96\t96\t')" > "$scratch/unordered.tsv"
expect 1 "#1244: a higher layer after a lower one is not front to back" windows_in_order "$scratch/unordered.tsv"
expect 1 "#1244: no window list is not in order" windows_in_order "$scratch/none.tsv"
flick_distance() { flick_order 1 "$scratch/flick.tsv" -60 > /dev/null; [ "$(cat flick-args.txt)" = "scroll 614 420 -60 0.125" ]; }
expect 0 "#1191: the flick posts the distance it was given" flick_distance

# #1221: a click on Hyper opened nothing on both tries of two live runs, and nothing kept said what
# was on screen: the window lists were written over and the retry's app output was not uploaded.
missing_kept() (
  mkdir -p "$scratch/missing/look"
  work="$scratch/missing" pid=77 data_dir="" hyper_at="512 648" last_gesture=${1:-click 512 648}
  echo at-click > "$work/gesture-before.tsv"; echo said > "$work/app-hover.out"
  rw() { echo now; }; js() { echo '"page"'; }; front_app() { echo fixture; }; screencapture() { echo png > "$3"; }
  keep_missing_panel hover first
  cd "$work/look/no-panel-first" && [ "$(cat windows-at-click.tsv windows.tsv app.txt screen.png | tr '\n' ' ')" = "at-click now said png " ] \
    && grep -q '^front: fixture' state.txt && grep -q page state.txt
)
expect 0 "#1221: a panel that did not open keeps what was on screen" missing_kept
no_click_kept() {
  rm -rf "$scratch/missing/look"
  ! missing_kept "click 500 344" && [ -s "$scratch/missing/look/no-panel-first/windows.tsv" ] && ! [ -e "$scratch/missing/look/no-panel-first/windows-at-click.tsv" ]
}
expect 0 "#1221: with no click on Hyper, an older gesture's list is not kept as that click's" no_click_kept
missing_kept
# The next click, on the fixture at 500,344: Hyper beside its place or gone with the pointer.
after_click_kept() (
  work="$scratch/missing" pid=77 last_gesture=$1
  rm -f "$work/look/no-panel-first/windows-click-ended.tsv"
  field_centre() { echo "500 344"; }
  hyper_at() { printf '205\t77\thyperme\t19\t1\t%s\t%s\t96\t96\t\n' "$1" "$2"; }
  hyper_at 464 600 > "$work/look/no-panel-first/windows-at-click.tsv"
  hyper_at 464 600 > "$work/gesture-after.tsv"
  rw() { if [ "$1" = pointer ]; then echo "pointer 500 344 left up"; else hyper_at 452 296; fi; }; front_app() { echo HyperMe; }
  keep_after_click first
  cat "$work/look/no-panel-first/after-click.txt"
)
after_click_told() {
  [ "$(after_click_kept "click 500 344")" = "last gesture: click 500 344
pointer 500 344 left up
front: HyperMe
Hyper in windows-at-click: 512 648
Hyper in windows: none
Hyper in windows-click-ended: 512 648
Hyper in windows-after-click: 500 344" ]
}
expect 0 "#1221: after the next click, where Hyper and the pointer were" after_click_told
# `front` made no click: the last list is the one of the click on Hyper, and is not told as another's.
no_click_told() {
  after_click_kept "click 512 648" > "$scratch/no-click.txt"
  grep -qx "last gesture: click 512 648" "$scratch/no-click.txt" && grep -qx "Hyper in windows-click-ended: no list" "$scratch/no-click.txt"
}
expect 0 "#1221: with no click on the fixture, the earlier click's list is not kept as its own" no_click_told
# In the run: straight after `front`, before the next click on Hyper writes over the list.
after_click_used() { grep -A1 '^    front$' "$root/scripts/rig-live.sh" | grep -qx '    keep_after_click first'; }
expect 0 "#1221: run 2d keeps it straight after the fixture's click" after_click_used
after_click_quiet() (
  work="$scratch/missing-none" pid=77; mkdir -p "$work"
  rw() { touch "$work/asked"; }
  keep_after_click first && [ -z "$(ls -A "$work")" ]
)
expect 0 "#1221: a panel that opened leaves nothing and asks nothing" after_click_quiet

echo "# $total failed"
[ "$total" -eq 0 ]
