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
#   live_close <list>                 the report's last line, `# exit N`, never 0 when the verdict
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
live_verdict() { # <checks list> [quarantined]
  local names quarantined
  quarantined=" $(echo "${2:-}" | tr '\n' ' ') "
  names=$(live_names "$1" 2> /dev/null)
  if [ -z "$names" ]; then
    echo "no check is listed in $1"
    return 1
  fi
  local t n red=0 line name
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
    # live_close turns the run's exit non-zero for it, through live_verdict.
    3) say "ok $1 # SKIP $(echo "$3" | tr '\n' ' ' | sed 's/ *$//')" ;;
    *) not_ok "$1" "$3" ;;
  esac
}

# report_check <check> <verdict> [arguments...]: runs the verdict and reports the check from it.
# scripts/rig-live.sh reports every check through here, never with a bare `ok` (the verifier of PR
# 959: a verdict's wiring to its line had no offline test), and scripts/test-rig-live.sh holds both.
report_check() {
  local name=$1 why status=0
  shift
  why=$("$@") || status=$?
  report_measured "$name" "$status" "$why"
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
live_close() {
  if ! live_verdict "$1" > /dev/null && [ "$failures" -eq 0 ]; then
    failures=1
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
  awk '
    /^not ok / { n++; if ($3 ~ /^[a-z_]+$/) print "- live::" $3 ": failed"; else print "- a check whose name is not a check name: failed"; next }
    /^ok [^ ]+ # SKIP/ { n++; if ($2 ~ /^[a-z_]+$/) print "- live::" $2 ": not measured"; else print "- a check whose name is not a check name: not measured"; next }
    /^ok / { n++; good++ }
    END { printf "\n%d of %d checks ok\n", good, n }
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
merge_reports() { # <checks> <first> <retry>
  local t line first retry n bad=0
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
    case "$line" in "ok $t") ;; *) bad=1 ;; esac
  done
  echo "# exit $bad"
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
