# shellcheck shell=bash
# Throwaway branch, never merged: which app is in front, 20 times. Sourced by scripts/rig-e2e.sh in place of its
# tests. Each round from the start: the fixture in front, a press, the card's step, Calculator in front, a click.
# Even rounds wait 2 s before the click. A round counts with the fixture in front at the press and at the step, and
# Calculator at the click. One control before the 20 and one after them, which waits 2 s, are the same without
# Calculator. They are outside the count; unless both pasted, there is no result.
# HyperMe's own reading is taken once the click has ended. A line is printed as each round ends; with fewer than 15
# that count there is no result. If the fixture does not come to the front for the first one, the run ends there and
# says which app was.
# shellcheck disable=SC2034,SC2154 # the library's own
AGENT_SPOKEN=$(jq -cn '[range(40) | "Hyper, ask the dentist for another day"]')
read_by_app() { curl -s --max-time 5 "$(rig_url /rig/front)" | jq -r '.front // "?"' 2> /dev/null; }
copied_shown() { page_has pill "Copied, not pasted"; }
# words_gone: the card answers, and has no such button. No answer is not "gone".
words_gone() { [ "$(js pill "return document.body.innerText.toLowerCase().includes('paste as text')")" = false ]; }
# one_round <name> <app in front at the click> <seconds before it>: sets fronts and result; fails at once when the
# fixture does not come to the front.
one_round() {
  local press step="" click="" began asked own_click="" away=0
  result="no step on the card"
  fronts=""
  if ! other_ready; then
    say "#   $1: the fixture is not in front; $(front_app) is"
    other_closes
    return 1
  fi
  hold_back searches || say "#   $1: the calendar could not be held"
  printf 'rig clipboard' | pbcopy
  press=$(front_app)
  say_next || say "#   $1: the press was not sent"
  if until_n 40 page_has pill "Looking at your calendar: dentist"; then
    step=$(front_app)
    if [ "$2" = Calculator ]; then open -a Calculator 2> /dev/null; fi
    for _ in $(seq 1 500); do
      if front_is "$2"; then break; fi
      sleep 0.02
    done
    began=$(now_ms)
    sleep "$3"
    click=$(front_app)
    asked=$(now_ms)
    press_pill "Paste as text"
    away=$((asked - began))
    result=neither
    # copied: the card says so. pasted: the card is gone with the words on the clipboard, looked at twice.
    # gone: the card is gone, and the clipboard is as it was.
    for _ in $(seq 1 25); do
      if copied_shown; then result=copied; break; fi
      if words_gone; then
        result=gone
        if [ "$(clip)" != "rig clipboard" ]; then
          sleep 0.3
          if copied_shown; then result=copied; elif words_gone; then result=pasted; fi
          break
        fi
      fi
      sleep 0.2
    done
    own_click=$(read_by_app)
  fi
  fronts="$press $step $click"
  say "# $1: $press at the press, $step at the step, $click at the click, $result, $away ms; HyperMe read ${own_click:-nothing}"
  let_go
  clear_pill
  # A paste gives the clipboard back after 2 s.
  sleep 3
  echo clear >> "$work/fixture.ctl"
  other_goes || say "#   $1: the fixture is not in front again; $(front_app) is"
  other_closed || say "#   $1: Calculator did not close"
  return 0
}
# control <number> <seconds>: one of the two controls.
control() {
  one_round "control $1" fixture "$2" || return 1
  if [ "$fronts $result" = "fixture fixture fixture pasted" ]; then controls=$((controls + 1)); fi
}
front_rounds() {
  local n fronts result counted=0 pasted=0 controls=0 why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  if control 1 0; then
    for n in $(seq 1 20); do
      if ! kill -0 "$pid" 2> /dev/null; then say "#   round $n: the app is not running"; break; fi
      one_round "round $n" Calculator $(((n + 1) % 2 * 2))
      case "$fronts $result" in
        "fixture fixture Calculator copied") counted=$((counted + 1)) ;;
        "fixture fixture Calculator pasted") counted=$((counted + 1)) pasted=$((pasted + 1)) ;;
        *) say "#   round $n does not count" ;;
      esac
    done
    control 2 2
  fi
  other_done
  say "# pasted in $pasted of $counted counted rounds; $controls of 2 controls pasted"
  [ "$counted" -ge 15 ] || bad "no result: fewer than 15 rounds count"
  [ "$controls" = 2 ] || bad "no result: a control did not paste"
  report front_rounds "$why"
}
start_of() { echo agent; }
tests=front_rounds
# The run ends with the count alone: no output of the app's.
finish() {
  stop
  capture_stop
  say "# exit $((failures > 0))"
  exit $((failures > 0))
}
