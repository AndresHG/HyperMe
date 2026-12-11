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
# cannot be read or names nothing is red: a run that checked nothing has not passed. Uses the
# end-to-end run's `tally`, which adds a `not ok` for each check not reported exactly once.
live_verdict() {
  local names
  names=$(live_names "$1" 2> /dev/null)
  if [ -z "$names" ]; then
    echo "no check is listed in $1"
    return 1
  fi
  # shellcheck disable=SC2034 # read by tally
  tests=$(echo "$names" | tr '\n' ' ')
  tally
  if grep -q '^not ok ' "$tap"; then
    grep '^not ok ' "$tap"
    return 1
  fi
  return 0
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
