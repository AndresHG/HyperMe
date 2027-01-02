# shellcheck shell=bash
# Throwaway branch, never merged: which app is in front, 20 times. Sourced by scripts/rig-e2e.sh in place of its
# tests. Each round from the start: Finder in front, a press, the card's step, Calculator in front, a click. Even
# rounds wait 2 s before the click. A round counts with Finder in front at the press and at the step, and
# Calculator at the click. HyperMe's own reading is taken once the click has ended. A line is
# printed as each round ends; with fewer than 15 that count there is no result.
# shellcheck disable=SC2034,SC2154 # the library's own
AGENT_SPOKEN=$(jq -cn '[range(40) | "Hyper, ask the dentist for another day"]')
front_app() { lsappinfo info -only name "$(lsappinfo front 2> /dev/null)" 2> /dev/null | sed -n 's/.*="\(.*\)"$/\1/p'; }
front_is() { [ "$(front_app)" = "$1" ]; }
read_by_app() { curl -s --max-time 5 "$(rig_url /rig/front)" | jq -r '.front // "?"' 2> /dev/null; }
# other_closed: no Calculator is left from the round before.
other_closed() { ! pgrep -x Calculator > /dev/null; }
copied_shown() { page_has pill "Copied, not pasted"; }
# words_gone: the card answers, and has no such button. No answer is not "gone".
words_gone() { [ "$(js pill "return document.body.innerText.toLowerCase().includes('paste as text')")" = false ]; }
front_rounds() {
  local n press step click began asked result away own_click counted=0 pasted=0 why=""
  agent_opened || bad "the switch was not saved"
  clear_pill
  for n in $(seq 1 20); do
    if ! kill -0 "$pid" 2> /dev/null; then say "#   round $n: the app is not running"; break; fi
    other_ready
    until_n 10 front_is Finder || say "#   round $n: Finder is not in front"
    hold_back searches || say "#   round $n: the calendar could not be held"
    printf 'rig clipboard' | pbcopy
    press=$(front_app)
    say_next || say "#   round $n: the press was not sent"
    result="no step on the card"
    step="" click="" own_click="" away=0
    if until_n 40 page_has pill "Looking at your calendar: dentist"; then
      step=$(front_app)
      open -a Calculator 2> /dev/null
      for _ in $(seq 1 500); do
        if front_is Calculator; then break; fi
        sleep 0.02
      done
      began=$(now_ms)
      if [ $((n % 2)) = 0 ]; then sleep 2; fi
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
    say "# round $n: $press at the press, $step at the step, $click at the click, $result, $away ms; HyperMe read ${own_click:-nothing}"
    if [ "$press $step $click" = "Finder Finder Calculator" ]; then
      case "$result" in copied | pasted) counted=$((counted + 1)) ;; *) say "#   round $n does not count" ;; esac
      if [ "$result" = pasted ]; then pasted=$((pasted + 1)); fi
    else
      say "#   round $n does not count"
    fi
    let_go
    clear_pill
    # A paste gives the clipboard back after 2 s.
    sleep 3
    other_goes
    until_n 10 other_closed || say "#   round $n: Calculator did not close"
  done
  say "# $counted rounds of 20 count; $pasted of them pasted"
  [ "$counted" -ge 15 ] || bad "no result: fewer than 15 rounds count"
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
