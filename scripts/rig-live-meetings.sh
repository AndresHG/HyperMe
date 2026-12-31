#!/bin/bash
# shellcheck disable=SC2154 # the caller sets the run's variables (work, root, gesture, flog, pid)
# Issue 1630: spec 1293's live checks with macOS's own streams (`real_streams`), sourced by
# scripts/rig-live.sh. A tone stands for each side: 440 Hz is what the call app plays, 880 Hz goes into
# the microphone. What HyperMe has open is asked of an outside witness, and what it kept is read from its
# files, in numbers (streams.py, tones.py and lost.py). The only sound that leaves the Mac is one meeting's
# invented tones, for three days (live.yml, "Keep the invented sound").
#
# The verdicts read the files of one folder, so scripts/test-rig-live.sh proves each one offline:
#   nothing_before_yes_verdict, own_file_verdict, dictation_inside_verdict, after_hang_up_verdict,
#   killed_recording_verdict, lost_sound_verdict, sitting_verdict
#
# A check whose instrument did not work is not measured (3), which is not green. So is one without its
# permissions, or with a question of macOS on the screen (scripts/rig-live-bundle.sh). And so is what needs the
# call's sound when the Mac itself lost it for good with no break of all sound before (live_mac_lost_it). Beside
# such a break HyperMe has to have it back (rig/live/lost.py): that passes, and says how often. A break of up to
# 100 ms that loses no recording passes too, when the other program told it (a cut without zeros does not show how
# much is missing there, only that it is under 50 ms); over 1 % of the call in them is not
# measured, and the hole of a repaired death does not count for that. A red anywhere wins over not measured.
# shellcheck source=scripts/rig-live-bundle.sh
. "$root/scripts/rig-live-bundle.sh"

LIVE_ME=880
LIVE_THEM=440
# After the hang-up each side has another tone: what is said then is known by it.
LIVE_ME_LATE=1320
LIVE_THEM_LATE=660

# live_open <file>: the seconds HyperMe had a stream open in that stretch, or empty when the witness did not
# see the call app's own stream meanwhile, which it must for its "none" to count.
live_open() { # <file> [any]: with `any`, another program than the call app will do
  jq -er --arg app "$MEET_BRAVE" --arg any "${2:-}" \
    'select(if $any == "any" then .others | length > 0 else .others | index($app) end) | .open | numbers' "$1" 2> /dev/null
}
# live_none <folder> <stretch> <what> [any]: none at all.
live_none() {
  local got
  got=$(live_open "$1/$2.json" "${4:-}")
  if [ -z "$got" ]; then echo "$3: the witness saw no stream of the call app either, so it proves nothing: '$(head -c 200 "$1/$2.json" 2> /dev/null)'"; return 1; fi
  if awk -v g="$got" 'BEGIN { exit !(g != 0) }'; then echo "$3: HyperMe had a stream open for $got s"; return 1; fi
}
# live_tone <file> <hz|other>: one digit for each second of that side, 1 with the tone.
live_tone() { jq -er --arg t "$2" 'if $t == "other" then .other else .with[$t] end' "$1" 2> /dev/null; }

# live_mac_lost_it <folder>: the whole second of the call's file at which this Mac stopped giving the call's
# sound to every recording, HyperMe's and the other program's alike (rig/live/lost.py); fails when it was not
# that. HyperMe losing it alone is HyperMe's, and red. The other program must have had the call's tone until
# then, or its silence says nothing.
live_mac_lost_it() {
  local at
  at=$(jq -er 'select(.both == true) | .heard | floor' "$1/lost.json" 2> /dev/null) || return 1
  live_until_lost "$(live_tone "$1/heard.json" "$LIVE_THEM")" "$at" || return 1
  jq -er '.them | floor' "$1/lost.json" 2> /dev/null
}
# live_until_lost <digits> <second>: that tone is there from the start (3 s for a stream to open) to that
# second, one whole second of it at least.
live_until_lost() { [[ "${1:0:$2}" =~ ^0{0,3}1+$ ]]; }
# live_without_break <digits> <second>: the digits without what is heard in that second and the one on each side.
live_without_break() { awk -v s="$1" -v at="$2" 'BEGIN { for (i = 1; i <= length(s); i++) printf "%s", (i >= at && i <= at + 2 ? "0" : substr(s, i, 1)); print "" }'; }
# live_wrong <folder>: what lost.py found wrong with the call's file, in samples; without its answer that is wrong.
live_wrong() { jq -er '.wrong | arrays | if length > 0 then join("; ") else "" end' "$1/lost.json" 2> /dev/null || echo "nobody could say what was lost of the call's sound"; }
# live_repaired <folder> <digits> <digit> [me_seconds]: the digits with that one in each second a repaired death or a
# small break touched, whose sound lost.py judged in samples. Without its answer they are as they were.
live_repaired() {
  awk -v s="$2" -v d="$3" -v at=" $(jq -r '(.'"${4:-seconds}"' // []) | join(" ")' "$1/lost.json" 2> /dev/null) " \
    'BEGIN { for (i = 1; i <= length(s); i++) printf "%s", (index(at, " " (i - 1) " ") ? d : substr(s, i, 1)); print "" }'
}
# live_say_elsewhere <folder>: the lines of HyperMe's log about an opening again outside this recording.
live_say_elsewhere() { jq -r '.elsewhere // [] | select(length > 0) | "HyperMe\u0027s log has \(length) opening(s) again outside this recording, at \(map("\(.) s") | join(", ")) from its start"' "$1/lost.json" 2> /dev/null; }
live_say_repaired() { jq -r '.repaired // [] | select(length > 0) | "the Mac took the call\u0027s sound from every recording \(length) time(s), and HyperMe had it back: missing \(map("\(.[0])-\(.[1]) s") | join(", "))"' "$1/lost.json" 2> /dev/null; }
# A Mac that drops all sound for some ms now and then: up to 1 % of the call passes, and is told (lost.py).
live_say_small() { jq -r '.small // {} | select((.count // 0) > 0) | "the Mac dropped all sound \(.count) time(s), \(.ms) ms in all, \(.percent) % of the call, as the other program heard too"' "$1/lost.json" 2> /dev/null; }
live_too_much() {
  jq -e '.much == true' "$1/lost.json" > /dev/null 2>&1 || return 1
  echo "not measured: the Mac dropped more than 1 % of the call"
}
# An opening again from before the recording: only a wrong clock can say so, and nothing read by it is proven.
live_wrong_clock() {
  jq -e '.elsewhere // [] | any(. < 0)' "$1/lost.json" > /dev/null 2>&1 || return 1
  echo "not measured: HyperMe's log has an opening again from before the recording, so its clock was not read right"
}
live_say_lost() { echo "not measured: this Mac stopped giving the call's sound to every recording at once, so nothing after it is proven: $(tr -d '\n' < "$1/lost.json")"; }
# live_recorded <folder>: whether the recording itself worked, without which nothing is proven by an absence.
# Every verdict asks it first.
live_recorded() {
  local got
  live_permitted "$1" || return $?
  [ -r "$1/started" ] || { echo "not measured: the app did not start for the meetings with real streams"; return 3; }
  got=$(jq -er .open "$1/recording.json" 2> /dev/null)
  if ! awk -v g="${got:-0}" 'BEGIN { exit !(g > 10) }'; then echo "the witness saw no recording after the yes: '$(head -c 200 "$1/recording.json" 2> /dev/null)'"; return 1; fi
}

# AC-3 (R-2): with the call on and its card left alone, and with a card closed, no stream, no file, no row;
# and the file of the meeting that did begin starts at the yes: it is no longer than from the yes to its end.
nothing_before_yes_verdict() {
  local d=$1 bad=0 n secs most
  live_recorded "$d" || return $?
  for n in alone closed; do
    [ -e "$d/$n-card" ] || { echo "$n: no Transcribe? came up"; bad=1; }
    [ -e "$d/$n-gone" ] || { echo "$n: the card did not go"; bad=1; }
    live_none "$d" "$n" "$n" || bad=1
    if [ "$(cat "$d/$n-kept" 2> /dev/null)" != "0 0" ]; then echo "$n: files of sound and rows before any yes: '$(cat "$d/$n-kept" 2> /dev/null)'"; bad=1; fi
  done
  most=$(cat "$d/yes-to-end" 2> /dev/null)
  for n in me them; do
    secs=$(jq -er .seconds "$d/$n.json" 2> /dev/null)
    if ! awk -v s="${secs:-none}" -v m="${most:-none}" 'BEGIN { exit !(s ~ /^[0-9.]+$/ && m ~ /^[0-9.]+$/ && s <= m + 1) }'; then
      echo "$n: ${secs:-no} s of sound kept, and it was ${most:-not known how many} s from the yes to the hang-up"
      bad=1
    fi
  done
  return "$bad"
}

# AC-35 (R-1, 6.1): each tone in its own file only, from the start to the end (3 s for a stream to open),
# and nothing else in either: HyperMe's own start sound was played meanwhile.
own_file_verdict() {
  local d=$1 lost why
  live_recorded "$d" || return $?
  [ -e "$d/own-sound" ] || { echo "not measured: the witness saw no sound of HyperMe's own, so its absence proves nothing"; return 3; }
  live_say_elsewhere "$d"
  why=$(live_wrong "$d")
  if [ -n "$why" ]; then
    echo "them: $why"
    own_file_faults "$d"
    return 1
  fi
  if why=$(own_file_faults "$d"); then
    live_say_repaired "$d"
    live_say_small "$d"
    if live_too_much "$d" || live_wrong_clock "$d"; then return 3; fi
    return 0
  fi
  # Everything it says must come from that one moment; then nothing is proven, and nothing is red.
  if lost=$(live_mac_lost_it "$d") && own_file_faults "$d" "$lost" > /dev/null; then live_say_lost "$d"; return 3; fi
  echo "$why"
  return 1
}
# own_file_faults <folder> [second at which the Mac lost the call's sound]: what is wrong with the two files.
# With that second, the call's side is asked for its tone until then alone, and the break of all sound just
# there may be heard as neither tone. So may each break after which HyperMe had it back, in both files, and each
# second in which lost.py found a small break that the other program told, and nothing else.
own_file_faults() {
  local d=$1 lost=${2:-} bad=0 n own not got at
  for n in me them; do
    if [ "$n" = me ]; then own=$LIVE_ME not=$LIVE_THEM; else own=$LIVE_THEM not=$LIVE_ME; fi
    got=$(live_tone "$d/$n.json" "$own")
    if [ "$n" = them ]; then got=$(live_repaired "$d" "$got" 1); fi
    if [ "$n" = them ] && [ -n "$lost" ]; then
      live_until_lost "$got" "$lost" || { echo "$n: its own tone is not there until it was lost: '$got'"; bad=1; }
    elif ! [[ "$got" =~ ^0{0,3}1.*10{0,2}$ ]]; then echo "$n: its own tone is not there from start to end: '$got'"; bad=1; fi
    for not in "$not" other; do
      got=$(live_tone "$d/$n.json" "$not")
      if [ "$not" = other ] && [ -n "$lost" ]; then got=$(live_without_break "$got" "$lost"); fi
      if [ "$n" = them ]; then got=$(live_repaired "$d" "$got" 0); elif [ "$not" = other ]; then
        for at in $(jq -r '.repaired // [] | .[][0] | floor' "$d/lost.json" 2> /dev/null); do got=$(live_without_break "$got" "$at"); done
        got=$(live_repaired "$d" "$got" 0 me_seconds)
      fi
      # The first and the last second may be cut in the middle of the tone.
      if ! [[ "$got" =~ ^[01]{0,3}0{10,}[01]{0,2}$ ]]; then
        # A dictation's edges are such cuts too: single seconds, in the user's own side only.
        if [ "$n:$not" != me:other ] || ! [[ "$got" =~ ^[01]{0,3}0+1?0+1?0+[01]{0,2}$ ]]; then
          echo "$n: it holds what is not its own ($not): '$got'"
          bad=1
        fi
      fi
    done
  done
  return "$bad"
}

# AC-14 (R-22, R-23): a dictation of 6 s in the middle: pasted; the Mac's sound not muted, while the same
# dictation with no meeting mutes it; its stretch, and that alone, silent in the user's file; the call goes on.
dictation_inside_verdict() {
  local d=$1 bad=0 got lost
  live_recorded "$d" || return $?
  grep -qx true "$d/mute-without.txt" 2> /dev/null || { echo "not measured: a dictation with no meeting did not mute the Mac either"; return 3; }
  if ! grep -qx pasted "$d/dictated.txt" 2> /dev/null; then echo "the dictation was not pasted: '$(cat "$d/dictated.txt" 2> /dev/null)'"; bad=1; fi
  if [ "$(grep -cx false "$d/mute-inside.txt" 2> /dev/null)" -lt 5 ] 2> /dev/null || grep -qvx false "$d/mute-inside.txt"; then
    echo "the call's sound was muted, or was not looked at: $(sort "$d/mute-inside.txt" 2> /dev/null | uniq -c | tr -s ' \n' ' ')"
    bad=1
  fi
  got=$(live_tone "$d/me.json" "$LIVE_ME")
  if ! [[ "$got" =~ ^0{0,3}1{5,}0{4,9}1{3,}0{0,2}$ ]]; then echo "the user's side does not leave out the dictation, and that alone: '$got'"; bad=1; fi
  live_say_elsewhere "$d"
  got=$(live_wrong "$d")
  if [ -n "$got" ]; then echo "the call's side did not go on through it: $got"; return 1; fi
  got=$(live_repaired "$d" "$(live_tone "$d/them.json" "$LIVE_THEM")" 1)
  if ! [[ "$got" =~ ^0{0,3}1{14,}0{0,2}$ ]]; then
    # Only this part needs the call's sound: any other fault is red, whatever the Mac did.
    if [ "$bad" = 0 ] && lost=$(live_mac_lost_it "$d") && live_until_lost "$got" "$lost"; then live_say_lost "$d"; return 3; fi
    echo "the call's side did not go on through it: '$got'"
    bad=1
  fi
  if [ "$bad" = 0 ]; then
    live_say_repaired "$d"
    live_say_small "$d"
    if live_too_much "$d" || live_wrong_clock "$d"; then return 3; fi
  fi
  return "$bad"
}

# AC-36 (R-30): all sound of the Mac held for 0.2 s, which kills every recording of a program's sound: HyperMe has
# the call's back within 2 s, by opening its own again, and the microphone's goes on whole; the sign stays, and
# macOS asks nothing. Nobody else records, so only HyperMe's own opening can have brought it back.
lost_sound_verdict() {
  local d=$1 bad=0 got why
  live_recorded "$d" || return $?
  if ! grep -qxE '[0-9.]+ [0-9.]+' "$d/held.txt" 2> /dev/null; then echo "not measured: the Mac's sound was not held: '$(head -c 200 "$d/held.txt" 2> /dev/null)'"; return 3; fi
  got=$(cat "$d/lost.json" 2> /dev/null)
  if ! jq -e '(.bit | type) == "boolean" and (.swaps | type) == "number" and (.wrong | type) == "array"' <<< "$got" > /dev/null 2>&1; then
    echo "nobody could say what was lost: '${got:0:200}'"
    return 1
  fi
  live_say_elsewhere "$d"
  why=$(jq -r '.wrong | join("; ")' <<< "$got")
  if [ -n "$why" ]; then echo "$why"; bad=1; fi
  if jq -e '.bit and .swaps == 0' <<< "$got" > /dev/null; then echo "the call's sound was lost, and HyperMe's log has no opening again"; bad=1; fi
  if [ "$(grep -cx yes "$d/sign.txt" 2> /dev/null)" -lt 5 ] 2> /dev/null || grep -qvx yes "$d/sign.txt"; then
    echo "the sign did not stay, or was not looked at: $(tr '\n' ' ' < "$d/sign.txt" 2> /dev/null)"
    bad=1
  fi
  if grep -q 'macOS asks' "$d/asked.txt" 2> /dev/null; then echo "after it, $(cat "$d/asked.txt")"; bad=1; fi
  jq -e '.recording == true and .meeting != null' "$d/after.json" > /dev/null 2>&1 || { echo "it does not record any more: '$(head -c 200 "$d/after.json" 2> /dev/null)'"; bad=1; }
  if [ "$bad" = 0 ]; then
    if live_wrong_clock "$d"; then return 3; fi
    if ! grep -qx 'after none' "$d/asked.txt" 2> /dev/null; then echo "not measured: nobody could see whether macOS asked something after it: '$(cat "$d/asked.txt" 2> /dev/null)'"; return 3; fi
    if ! jq -e .bit <<< "$got" > /dev/null; then echo "not measured: the Mac's sound was held, and no recording was lost by it: ${got:0:300}"; return 3; fi
    jq -r '"the call\u0027s sound was away \(.back) s; HyperMe opened its recording again \(.swaps) time(s)"' <<< "$got"
  fi
  return "$bad"
}

# AC-6 (R-12, R-13): the call app hangs up: Call ended comes, and with no answer there is no stream from
# second 32 on; what was said after the hang-up is in no file.
after_hang_up_verdict() {
  local d=$1 bad=0 n hz got
  live_recorded "$d" || return $?
  [ -e "$d/ended-card" ] || { echo "no Call ended after the hang-up"; bad=1; }
  live_none "$d" after-32 "32 s after the hang-up" any || bad=1
  jq -e '.recording == false and .meeting == null' "$d/ended.json" > /dev/null 2>&1 || { echo "the meeting is not closed: '$(head -c 200 "$d/ended.json" 2> /dev/null)'"; bad=1; }
  if [ "$(cat "$d/files" 2> /dev/null)" != "me.wav them.wav" ]; then echo "its files are '$(cat "$d/files" 2> /dev/null)'"; bad=1; fi
  for n in me them; do
    for hz in "$LIVE_ME_LATE" "$LIVE_THEM_LATE"; do
      got=$(live_tone "$d/$n.json" "$hz")
      if ! [[ "$got" =~ ^0+$ ]]; then echo "$n: it holds what came after the hang-up ($hz Hz): '$got'"; bad=1; fi
    done
  done
  # Its own instrument: those tones were in the Mac when HyperMe still had its streams.
  got=$(cat "$d/late-tones" 2> /dev/null)
  if [ "$got" != 2 ]; then echo "only ${got:-0} of the 2 tones of after the hang-up were played"; bad=1; fi
  return "$bad"
}

# AC-9 (R-16): killed while it records, no stream from 2 s on; with its loop held, none from 7 s on.
# Only the half with the loop held can be shown red on a Mac: no fault in the app keeps a stream open once
# macOS has killed it, so the other half is shown red offline alone (scripts/test-rig-live.sh).
# Killed needs a start of its own: when that never came, its half is not measured, and the other is still judged.
killed_recording_verdict() {
  local d=$1 bad=0 n got halves="killed held"
  live_recorded "$d" || return $?
  [ -e "$d/started-again" ] || halves=held
  for n in $halves; do
    got=$(jq -er .open "$d/$n-before.json" 2> /dev/null)
    # The last second before it, all of it.
    if ! awk -v g="${got:-0}" 'BEGIN { exit !(g >= 0.95) }'; then echo "$n: it was not recording just before: '$(head -c 200 "$d/$n-before.json" 2> /dev/null)'"; bad=1; fi
  done
  if [ -e "$d/started-again" ]; then live_none "$d" killed-after "2 s after it was killed" || bad=1; fi
  live_none "$d" held-after "7 s after its loop stood still" || bad=1
  # It was the deadline that closed them: they were open when the hold began, and for some 4 to 6 s of it.
  got=$(live_open "$d/held-closing.json")
  if ! awk -v g="${got:-0}" 'BEGIN { exit !(g > 3.5) }'; then echo "held: the streams were open for ${got:-no known} s after the hold was asked for, so something else closed them"; bad=1; fi
  [ -e "$d/held-asked" ] || { echo "held: the rig refused to hold the loop"; bad=1; }
  # Nor was it the meeting's own end.
  jq -e '.recording == true and .meeting != null' "$d/held.json" > /dev/null 2>&1 || { echo "held: the meeting had ended by itself: '$(head -c 200 "$d/held.json" 2> /dev/null)'"; bad=1; }
  if [ "$bad" = 0 ] && ! [ -e "$d/started-again" ]; then echo "not measured: the app did not start again, to be killed while it records"; return 3; fi
  return "$bad"
}

# AC-8 (R-17): a real lock closes the meeting at once (2 s for the witness to see it), and nothing starts
# again by itself. macOS itself must say that the screen was locked.
lock_ends_verdict() {
  local d=$1 bad=0 got
  live_recorded "$d" || return $?
  grep -qx yes "$d/locked" 2> /dev/null || { echo "not measured: the screen was not locked: '$(cat "$d/locked" 2> /dev/null)'"; return 3; }
  # The lock closed it, and not an end of its own before.
  got=$(jq -er .open "$d/lock-before.json" 2> /dev/null)
  if ! awk -v g="${got:-0}" 'BEGIN { exit !(g >= 0.95) }'; then echo "it was not recording just before the lock: '$(head -c 200 "$d/lock-before.json" 2> /dev/null)'"; bad=1; fi
  live_none "$d" after-lock "2 s after the lock" || bad=1
  jq -e '.recording == false and .meeting == null' "$d/ended.json" > /dev/null 2>&1 || { echo "the meeting is not closed: '$(head -c 200 "$d/ended.json" 2> /dev/null)'"; bad=1; }
  got=$(cat "$d/rows" 2> /dev/null)
  if [ "$got" != 1 ]; then echo "there are '$got' meetings, not the one of before the lock"; bad=1; fi
  return "$bad"
}

# AC-15 (R-24, section 8), with and without a meeting in one start of the app, on a hosted Mac.
# <folder>/{before,inside,after}-{key,text}.txt: a dictation's times in ms, one a line.
# <folder>/memory.txt: `<moment> <KiB>`; <folder>/cpu.txt: `<moment> <% of a core>`.
# Red: a dictation in the meeting over its budget by comparison, and the meeting's own limits. What a
# hosted Mac says of the absolute key-down is said, not judged (design 9); Apple's recognizer does not run
# there, so its share is in none of these numbers.
# Not seen red on a Mac: each of its limits is shown red offline alone (scripts/test-rig-live.sh).
LIVE_BUDGET_ROWS=10
LIVE_KEY_MORE_MS=5
LIVE_TEXT_MS=800
LIVE_OPEN_KIB=409600
LIVE_GROWTH_KIB=10240
LIVE_OPEN_CPU=15
# After a meeting, "the same as before it" (section 8): what the soak lets 25 dictations add.
LIVE_AFTER_KIB=5120
live_median() { grep -E '^[0-9]+(\.[0-9]+)?$' "$1" 2> /dev/null | sort -n | awk '{ v[NR] = $1 } END { if (NR) print (v[int((NR + 1) / 2)] + v[int((NR + 2) / 2)]) / 2 }'; }
live_at() { awk -v m="$2" '$1 == m && $2 ~ /^[0-9]+(\.[0-9]+)?$/ { print $2; exit }' "$1" 2> /dev/null; }
live_over() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a > b) }'; }
# sitting_verdict: what the reader of the sitting said of this Mac's own 20 minutes. A hosted Mac is known to lose
# sound by itself. Who lost it (rig/live/whose.py) is told beside it and changes nothing here.
sitting_verdict() {
  local d=$1 code
  live_recorded "$d" || return $?
  code=$(cat "$d/candidate-status.txt" 2> /dev/null)
  jq -r '"\(.verdict): \([.call, .wrong, .why] | add | join("; ")) \({seconds, heard, small, repaired, missing, me_zeros} | tojson)"' "$d/candidate.json" 2> /dev/null \
    || { echo "the reader said nothing: status '$code'"; return 1; }
  case "$code" in 0 | 3) return "$code" ;; *) return 1 ;; esac
}
meeting_budgets_verdict() {
  local d=$1 bad=0 when what n key_without key_with text_without text_with five twenty idle after cpu cpu_after
  live_recorded "$d" || return $?
  grep -qx yes "$d/whole" 2> /dev/null || { echo "not measured: the meeting did not record for its 20 minutes"; return 3; }
  for when in before inside after; do
    for what in key text; do
      n=$(grep -cE '^[0-9]+(\.[0-9]+)?$' "$d/$when-$what.txt" 2> /dev/null)
      if [ "${n:-0}" -lt "$LIVE_BUDGET_ROWS" ]; then echo "not measured: ${n:-0} times of $what $when the meeting, under $LIVE_BUDGET_ROWS"; return 3; fi
    done
  done
  for when in idle minute-5 minute-20 after; do
    [ -n "$(live_at "$d/memory.txt" "$when")" ] || { echo "not measured: no reading of the memory at '$when'"; return 3; }
  done
  for when in idle inside after; do
    [ -n "$(live_at "$d/cpu.txt" "$when")" ] || { echo "not measured: no reading of the processor at '$when'"; return 3; }
  done
  # Before and after together, so a Mac that slows down by itself is not the meeting's doing.
  cat "$d/before-key.txt" "$d/after-key.txt" > "$d/without-key.txt"
  cat "$d/before-text.txt" "$d/after-text.txt" > "$d/without-text.txt"
  key_without=$(live_median "$d/without-key.txt") key_with=$(live_median "$d/inside-key.txt")
  text_without=$(live_median "$d/without-text.txt") text_with=$(live_median "$d/inside-text.txt")
  idle=$(live_at "$d/memory.txt" idle) five=$(live_at "$d/memory.txt" minute-5)
  twenty=$(live_at "$d/memory.txt" minute-20) after=$(live_at "$d/memory.txt" after)
  cpu=$(live_at "$d/cpu.txt" inside) cpu_after=$(live_at "$d/cpu.txt" after)
  echo "key-down to recording, median: $key_without ms without a meeting, $key_with with"
  echo "key release to text, median: $text_without ms without, $text_with with"
  echo "memory in KiB: $idle before, $five at minute 5, $twenty at minute 20, $after after; processor: $(live_at "$d/cpu.txt" idle)% before, $cpu% inside, $cpu_after% after"
  if live_over "$key_with" "$(awk -v k="$key_without" -v m="$LIVE_KEY_MORE_MS" 'BEGIN { print k + m }')"; then echo "a dictation starts over $LIVE_KEY_MORE_MS ms later in a meeting"; bad=1; fi
  if live_over "$text_with" "$LIVE_TEXT_MS"; then echo "the text takes over $LIVE_TEXT_MS ms in a meeting"; bad=1; fi
  if live_over "$twenty" "$LIVE_OPEN_KIB"; then echo "a meeting takes over $LIVE_OPEN_KIB KiB"; bad=1; fi
  if live_over "$((twenty - five))" "$LIVE_GROWTH_KIB"; then echo "the memory grows by over $LIVE_GROWTH_KIB KiB from minute 5 to 20"; bad=1; fi
  if live_over "$cpu" "$LIVE_OPEN_CPU"; then echo "a meeting takes over $LIVE_OPEN_CPU% of a core"; bad=1; fi
  if live_over "$((after - idle))" "$LIVE_AFTER_KIB"; then echo "over $LIVE_AFTER_KIB KiB stay after the meeting"; bad=1; fi
  if live_over "$cpu_after" "$IDLE_LIVE_CPU"; then echo "over $IDLE_LIVE_CPU% of a core stays after the meeting"; bad=1; fi
  return "$bad"
}

# --- The run ----------------------------------------------------------------------------------------

# meet_keep <folder> <moment>: what the app says of its meeting now.
meet_keep() { rig_get /rig/meeting > "$1/$2.json"; }
live_now() { python3 -I "$root/rig/live/streams.py" now; }
# live_stretch <name> <from> [to]: what the witness saw of HyperMe in that stretch, by default until now.
# Nothing when the witness has died, and every verdict is red without its file.
live_stretch() {
  kill -0 "$live_witness" 2> /dev/null || { echo "the witness had ended before $1" >> "$live_dir/tools.txt"; return 1; }
  python3 -I "$root/rig/live/streams.py" "$live_dir/witness.jsonl" "$pid" "$2" "${3:-$(live_now)}" > "$live_dir/$1.json" 2>> "$live_dir/tools.txt"
}
live_tones() { python3 -I "$root/rig/live/tones.py" "$1" "$LIVE_ME" "$LIVE_THEM" "$LIVE_ME_LATE" "$LIVE_THEM_LATE" 2>> "$live_dir/tools.txt"; }
# live_clock: how far the wall clock is ahead of the witness's, and of the one HyperMe's log counts by, which goes
# on while the Mac sleeps.
live_clock() { python3 -I -c 'import time; print(*(time.time() - time.clock_gettime(c) for c in (time.CLOCK_UPTIME_RAW, time.CLOCK_MONOTONIC_RAW)))'; }
# live_lost <the call's file> <the microphone's>: what is missing in them, and whose fault that is, by the other
# program and HyperMe's log.
live_lost() {
  live_clock > "$live_dir/clock.txt"
  # shellcheck disable=SC2046 # the two clocks
  python3 -I "$root/rig/live/lost.py" call "$1" "$2" "$(head -1 "$live_dir/started-ms")" "$live_dir/heard/system.wav" \
    "$live_dir/heard.jsonl" "$live_dir/logs/warnings.log" $(cat "$live_dir/clock.txt") "$LIVE_THEM" "$LIVE_ME" 2>> "$live_dir/tools.txt"
}
# live_freeze <seconds>: holds all sound of this Mac. Only on a GitHub-hosted Mac, which is asked right here and
# again by freeze.py; NEVER on a person's. Prints when it began and ended, by the witness's clock.
live_freeze() {
  live_hosted || { echo "REFUSED: the sound is held only on a GitHub-hosted Mac"; return 2; }
  sudo python3 -I "$root/rig/live/freeze.py" "$1" 2>&1 && return 0
  # Whatever became of it, the Mac has its sound again.
  sudo killall -CONT coreaudiod 2>&1
  return 1
}
# live_last_second <name>: what was open in the second that ends now.
live_last_second() {
  local to
  to=$(live_now)
  live_stretch "$1" "$(awk -v t="$to" 'BEGIN { print t - 1 }')" "$to"
}
live_kept() { echo "$(meet_files) $(task_db 'SELECT count(*) FROM meeting')"; }
# live_call_on: a call in the owner's browser: it holds the microphone and plays the call's tone.
live_call_on() {
  "$live_dir/Call.app/Contents/MacOS/Call" call --mic --tone "$LIVE_THEM" --secs 2400 >> "$live_dir/call.jsonl" 2>&1 &
  live_call=$!
}
live_call_off() { [ -n "$live_call" ] && kill "$live_call" 2> /dev/null && wait "$live_call" 2> /dev/null; live_call=""; }
live_mirror=""
# live_speak <hz>: that tone into the microphone, until the next. A person's voice is played by no program, and
# this one is: the tap of every other program heard it on one channel too (run 52295344166). So its opposite
# goes to the other device, where nobody has a microphone open: in the tap's mix the two are silence.
# live_listen_best says whether it is so on this Mac.
live_speak() {
  local played
  [ -n "$live_voice" ] && kill "$live_voice" 2> /dev/null && wait "$live_voice" 2> /dev/null
  live_voice=""
  [ -n "${1:-}" ] || return 0
  played=(call --device "BlackHole 16ch" --channel 3)
  [ -z "$live_mirror" ] || played=(voice --by "$live_mirror")
  "$live_dir/meet" "${played[@]}" --tone "$1" --secs 2400 >> "$live_dir/voice.jsonl" 2>&1 &
  live_voice=$!
}
# live_mute <file>: whether the Mac's sound is muted, five times a second for 6 s.
live_mute() {
  local n
  for n in $(seq 1 30); do
    osascript -e 'output muted of (get volume settings)' 2>&1
    sleep 0.2
  done > "$1"
}
# live_dictate <file of mutes> <file of the outcome>: a dictation of 6 s into the fixture.
live_dictate() {
  local before
  before=$(done_count)
  rig_post /rig/press/6000 > /dev/null
  live_mute "$1"
  # shellcheck disable=SC2329 # called through until_n
  live_dictated() { [ "$(done_count)" -gt "${before:-0}" ] 2> /dev/null && newest_traced; }
  # The newest one done may be an earlier one's.
  if until_n 20 live_dictated; then outcome_of_newest; else echo "no dictation 20 s after the press"; fi > "$2" 2>&1
}
live_recording() { meet_is '.recording and .state == "Recording"'; }
# live_yes: "Start meeting", its card and a yes; live_yes_at is the moment just after the press.
live_yes() {
  meet start > /dev/null && until_n 10 meet_card_up && meet_answer Transcribe && live_yes_at=$(live_now) && until_n 10 live_recording || return 1
  # Only for say_unseen: a store that cannot be read now is no missing yes.
  task_db "SELECT started_ms FROM meeting" >> "$live_dir/started-ms" || true
}
live_scenario() {
  echo "data_dir = \"$data_dir\"
logs_dir = \"$live_dir/logs\"
meetings = true
real_streams = true
real_call_sense = true
[speech]
transcript = \"remind me to water the plants on friday\"
delay_ms = 120
[cleanup]
text = \"$cleaned\""
}

# live_begin <folder> <seconds>: the tools, the devices and the witness, for that long at most.
live_begin() {
  local n
  live_dir="$work/$1" live_call="" live_voice="" live_witness=""
  data_dir="$live_dir/data"
  mkdir -p "$live_dir/Call.app/Contents/MacOS"
  if ! swiftc -O -swift-version 5 -target arm64-apple-macosx26.0 "$root/rig/probe/meet/Meet.swift" -o "$live_dir/meet" 2> "$live_dir/meet-build.txt"; then
    say "#   rig/probe/meet/Meet.swift did not compile; no meeting with real streams"
    return 1
  fi
  # Brave, by its identity: the browser whose calls bring the card by themselves.
  cp "$live_dir/meet" "$live_dir/Call.app/Contents/MacOS/Call"
  cat > "$live_dir/Call.app/Contents/Info.plist" << PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$MEET_BRAVE</string>
<key>CFBundleExecutable</key><string>Call</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSMicrophoneUsageDescription</key><string>HyperMe's test rig</string>
</dict></plist>
PLIST
  codesign --force --sign - "$live_dir/Call.app" 2>> "$live_dir/tools.txt"
  # The run's own tone would be in every file.
  if [ -n "$tone_pid" ]; then
    n=$(pgrep -P "$tone_pid")
    # shellcheck disable=SC2086 # one argument per pid
    kill "$tone_pid" $n 2> /dev/null
    tone_pid=""
  fi
  live_input=$(SwitchAudioSource -c -t input 2> /dev/null)
  if ! SwitchAudioSource -t input -s "BlackHole 16ch" > /dev/null 2>&1; then
    say "#   there is no BlackHole 16ch; no meeting with real streams"
    return 1
  fi
  "$live_dir/meet" witness --secs "$2" > "$live_dir/witness.jsonl" 2>> "$live_dir/tools.txt" &
  live_witness=$!
  # Without its permissions nothing here would be measured: it stops before the app starts.
  live_ready || { live_end; return 1; }
}
# live_end: the tones, the witness and the devices as they were.
live_end() {
  say_unseen "${live_dir##*/}" "$live_dir/logs/warnings.log" "$live_dir/started-ms"
  live_call_off
  live_speak
  kill "$live_witness" 2> /dev/null
  [ -n "${live_input:-}" ] && SwitchAudioSource -t input -s "$live_input" > /dev/null 2>&1
  live_end_app
  data_dir="" live_app=""
}

# meetings_with_real_streams: AC-3, AC-35, AC-14, AC-6 and AC-9 in two starts, about 5 minutes. Last in
# the run: it takes the sound devices for itself, and gives them back.
meetings_with_real_streams() {
  local yes hang from id
  live_begin real-streams 900 || return
  front
  if HYPERME_NO_WALKTHROUGH=1 start_app real-streams "$(live_scenario)"; then
    sleep "$SETTLED_S" # #1221
    live_look started
    presence key || true
    front
    live_speak "$LIVE_ME"
    sleep 2
    # With no meeting: a dictation mutes the Mac, and HyperMe's own sounds are heard.
    from=$(live_now)
    live_dictate "$live_dir/mute-without.txt" "$live_dir/dictated-before.txt"

    # The card that comes by itself, left alone; then one that is closed.
    from=$(live_now)
    live_call_on
    until_n 20 meet_card_up && : > "$live_dir/alone-card"
    until_n 40 meet_card_gone && : > "$live_dir/alone-gone"
    sleep 3
    live_stretch alone "$from"
    live_kept > "$live_dir/alone-kept"
    from=$(live_now)
    meet start > /dev/null
    until_n 10 meet_card_up && : > "$live_dir/closed-card"
    meet_answer Close && until_n 5 meet_card_gone && : > "$live_dir/closed-gone"
    sleep 5
    live_stretch closed "$from"
    live_kept > "$live_dir/closed-kept"

    # The yes, and a dictation in the middle.
    front
    if live_yes; then echo yes > "$live_dir/started"; fi
    yes=${live_yes_at:-$(live_now)}
    id=$(meet_now .meeting)
    live_beside 45
    sleep 12
    from=$(live_now)
    live_dictate "$live_dir/mute-inside.txt" "$live_dir/dictated.txt"
    # HyperMe's start sound, seen from outside, while the meeting was on.
    if jq -se --argjson p "$pid" --argjson f "$from" 'any(.[]; .pid == $p and .plays == true and .t >= $f)' "$live_dir/witness.jsonl" > /dev/null 2>&1; then : > "$live_dir/own-sound"; fi
    sleep 10
    live_stretch recording "$yes"

    # The call app hangs up; another tone on each side from then on.
    live_call_off
    hang=$(live_now)
    awk -v a="$yes" -v b="$hang" 'BEGIN { printf "%.1f\n", b - a }' > "$live_dir/yes-to-end"
    live_speak "$LIVE_ME_LATE"
    "$live_dir/meet" call --tone "$LIVE_THEM_LATE" --secs 25 > "$live_dir/late.jsonl" 2>&1 &
    until_n 10 meet_is '.card == "CallEnded"' && : > "$live_dir/ended-card"
    until_n 40 meet_is '.recording == false and .meeting == null'
    while awk -v n="$(live_now)" -v h="$hang" 'BEGIN { exit !(n < h + 32) }'; do sleep 0.5; done
    # Another program with the microphone, for the witness to see while HyperMe has none.
    "$live_dir/meet" call --mic --secs 6 > /dev/null 2>&1 &
    sleep 7
    awk -v h="$hang" 'BEGIN { print h + 32 }' > "$live_dir/hang-32"
    live_stretch after-32 "$(cat "$live_dir/hang-32")"
    meet_keep "$live_dir" ended
    grep -h '"ev":"tone_started"' "$live_dir/late.jsonl" "$live_dir/voice.jsonl" | grep -c "\"hz\":\($LIVE_ME_LATE\|$LIVE_THEM_LATE\)" > "$live_dir/late-tones" || true
    # Read before the steps after a meeting make its sound smaller.
    find "$(meet_folder "$id")" -type f -exec basename {} \; 2> /dev/null | sort | tr '\n' ' ' | sed 's/ $//' > "$live_dir/files"
    live_tones "$(meet_folder "$id")/me.wav" > "$live_dir/me.json"
    live_tones "$(meet_folder "$id")/them.wav" > "$live_dir/them.json"
    live_tones "$live_dir/heard/system.wav" > "$live_dir/heard.json"
    live_lost "$(meet_folder "$id")/them.wav" "$(meet_folder "$id")/me.wav" > "$live_dir/lost.json"
    # Only made-up tones are in them: kept for a few days, to see whose a hole or a strange sound is.
    mkdir -p "$live_dir/kept"
    cp "$(meet_folder "$id")/me.wav" "$(meet_folder "$id")/them.wav" "$live_dir/kept/" 2>> "$live_dir/tools.txt"
    cp "$live_dir/heard/system.wav" "$live_dir/kept/heard-system.wav" 2>> "$live_dir/tools.txt"

    # Its loop held for 12 s: the streams close by themselves.
    live_speak "$LIVE_ME"
    live_call_on
    sleep 1
    if live_yes; then
      sleep 8
      live_last_second held-before
      from=$(live_now)
      meet loop/holds > /dev/null && : > "$live_dir/held-asked"
      # The hold is of 12 s and begins within one turn of the loop. Looked at while it lasts: once the loop
      # goes on it asks for the streams again.
      sleep 10
      # Not until now: a slow look would reach the moment in which the loop asks for them again.
      live_stretch held-closing "$from" "$(awk -v f="$from" 'BEGIN { print f + 7 }')"
      live_stretch held-after "$(awk -v f="$from" 'BEGIN { print f + 7 }')" "$(awk -v f="$from" 'BEGIN { print f + 10 }')"
      meet_keep "$live_dir" held
    fi
    sleep 4
    stop
    # With the call on, its card would come by itself before the yes.
    live_call_off

    # Killed while it records.
    if HYPERME_NO_WALKTHROUGH=1 start_app real-streams-killed "$(live_scenario)"; then
      : > "$live_dir/started-again"
      sleep "$SETTLED_S"
      live_call_on
      sleep 1
      if live_yes; then
        sleep 8
        live_last_second killed-before
        from=$(live_now)
        kill -9 "$pid"
        wait "$pid" 2> /dev/null
        sleep 7
        live_stretch killed-after "$(awk -v f="$from" 'BEGIN { print f + 2 }')"
      fi
    else
      say "#   real streams, the second start: $(live_not_started)"
    fi
  else
    say "#   real streams: $(live_not_started)"
  fi
  live_look end
  stop
  live_end
}

# meeting_gets_its_sound_back: AC-36, about two and a half minutes. A recording of its own, after the others: what
# holding the sound does to a Mac may last. From then on nobody but HyperMe opens a recording, since any new
# one may bring the old ones back (run 52475521136): no live_beside here, and the call and the voice go on.
meeting_gets_its_sound_back() {
  local from id n
  start_wanted real-freeze || return 0
  live_begin real-freeze 300 || return
  if HYPERME_NO_WALKTHROUGH=1 start_app real-freeze "$(live_scenario)"; then
    sleep "$SETTLED_S"
    live_speak "$LIVE_ME"
    live_call_on
    sleep 1
    from=$(live_now)
    if live_yes; then
      echo yes > "$live_dir/started"
      id=$(meet_now .meeting)
      sleep 10
      # The run had its permissions until here. What macOS asks after it is HyperMe's own doing.
      live_look end
      live_freeze 0.2 > "$live_dir/held.txt"
      for n in 1 2 3 4 5 6 7 8 9 10; do
        sleep 1
        if meet_sign_up; then echo yes; else echo "no, at $n s"; fi
      done > "$live_dir/sign.txt"
      meet_keep "$live_dir" after
      live_stretch recording "$from"
      live_look after "$live_dir/asked.txt"
      live_call_off
      until_n 45 meet_is '.recording == false and .meeting == null' || say "#   real freeze: the meeting did not close"
      live_clock > "$live_dir/clock.txt"
      # shellcheck disable=SC2046 # the two clocks, and two moments
      python3 -I "$root/rig/live/lost.py" frozen "$(meet_folder "$id")/them.wav" "$(meet_folder "$id")/me.wav" "$(head -1 "$live_dir/started-ms")" \
        "$live_dir/logs/warnings.log" $(cat "$live_dir/clock.txt") $(cat "$live_dir/held.txt") "$LIVE_THEM" "$LIVE_ME" > "$live_dir/lost.json" 2>> "$live_dir/tools.txt"
      # Its two sides, of made-up tones only as well.
      mkdir -p "$live_dir/kept"
      cp "$(meet_folder "$id")/me.wav" "$(meet_folder "$id")/them.wav" "$live_dir/kept/" 2>> "$live_dir/tools.txt"
    fi
  else
    say "#   real freeze: $(live_not_started)"
  fi
  stop
  live_end
}

# shellcheck disable=SC2329 # called through until_n
live_locked() { ioreg -n Root -d1 -a | plutil -extract IOConsoleLocked raw - 2>> "$live_dir/tools.txt" | grep -qx true; }
# meeting_ends_at_a_lock: AC-8, about a minute and a half. Nobody can unlock a hosted Mac, so it is a run of
# its own (--lock), after everything else of the job, the retry included.
meeting_ends_at_a_lock() {
  local from
  live_begin real-lock 300 || return
  if HYPERME_NO_WALKTHROUGH=1 start_app real-lock "$(live_scenario)"; then
    sleep "$SETTLED_S"
    live_speak "$LIVE_ME"
    live_call_on
    sleep 1
    from=$(live_now)
    if live_yes; then echo yes > "$live_dir/started"; fi
    sleep 12
    live_stretch recording "$from"
    live_last_second lock-before
    # Here, since nothing can be asked of a locked screen; the lock ends the run.
    live_look end
    osascript -e 'tell application "System Events" to key code 12 using {control down, command down}' >> "$live_dir/tools.txt" 2>&1
    if until_n 10 live_locked; then echo yes; else echo "macOS does not say so"; fi > "$live_dir/locked"
    from=$(live_now)
    sleep 10
    live_stretch after-lock "$(awk -v f="$from" 'BEGIN { print f + 2 }')"
    meet_keep "$live_dir" ended
    task_db 'SELECT count(*) FROM meeting' > "$live_dir/rows"
  else
    say "#   real lock: $(live_not_started)"
  fi
  stop
  live_end
}

# live_times <before|inside|after>: ten dictations, and how long each took to start and to give its text.
live_times() {
  local n since tool
  tool=$(hm_quality_tool) || { say "#   no hyperme-quality build for the dictations' times"; return; }
  since=$(now_ms)
  for n in $(seq 1 "$LIVE_BUDGET_ROWS"); do
    rig_post /rig/press > /dev/null
    sleep 6
  done
  "$tool" budgets --db "$data_dir/history/history.sqlite3" --since-ms "$since" --each key_down > "$live_dir/$1-key.txt" 2>> "$live_dir/tools.txt"
  "$tool" budgets --db "$data_dir/history/history.sqlite3" --since-ms "$since" --each release_to_text > "$live_dir/$1-text.txt" 2>> "$live_dir/tools.txt"
}
live_memory() { echo "$1 $(app_kib "$1")" >> "$live_dir/memory.txt"; }
# live_cpu <moment>: the processor time of a minute in which nobody dictates.
live_cpu() {
  local pids before after
  pids=$(app_pids | tr '\n' ' ')
  [ -n "${pids// /}" ] || return
  # shellcheck disable=SC2086 # one argument per pid
  before=$(hm_cpu_seconds $pids)
  sleep 60
  # shellcheck disable=SC2086
  after=$(hm_cpu_seconds $pids)
  echo "$1 $(idle_cpu_pct "$before" "$after" 60)" >> "$live_dir/cpu.txt"
}
# live_keep_going <until>: until that second of the witness's clock. Tones are no words, so HyperMe asks
# whether the meeting goes on, and is told so as a person would. Fails when it records no more.
live_keep_going() {
  while awk -v n="$(live_now)" -v u="$1" 'BEGIN { exit !(n < u) }'; do
    if meet_is '.card == "CallEnded" or .card == "StillThere"'; then live_press_keep_going; fi
    meet_is .recording || return 1
    sleep 3
  done
}
live_press_keep_going() {
  local x y
  sleep 1 # The button counts once it has been there for half a second.
  { meet_sign_button "Keep going" || meet_sign_open "Keep going"; } && read -r x y < "$work/panel/sign-button.txt" \
    && "$gesture" click "$x" "$y" && front
}

# live_raw_kept: the call's raw sound, compressed with nothing lost, and what is in its gaps. After the app has ended.
live_raw_kept() {
  local one
  say "#   sitting: the raw call sound has $(cat "$live_dir"/raw/*.raw 2> /dev/null | wc -c | awk '{ printf "%.1f MB", $1 / 1e6 }')"
  mkdir -p "$live_dir/kept"
  for one in "$live_dir"/raw/*.raw; do
    if gzip "$one" 2>> "$live_dir/tools.txt" && gzip -t "$one.gz" 2>> "$live_dir/tools.txt"; then mv "$one.gz" "$live_dir/kept/"; else say "#   sitting: $(basename "$one") could not be compressed"; fi
  done
  python3 -I "$root/rig/live/raw-gaps.py" "$live_dir"/kept/*.raw.gz > "$live_dir/raw-gaps.txt" 2>&1 || say "#   sitting: the raw call sound was not read whole"
  say "#   sitting: compressed, $(cat "$live_dir"/kept/*.raw.gz 2> /dev/null | wc -c | awk '{ printf "%.1f MB", $1 / 1e6 }')"
  while read -r one; do say "#   $one"; done < <(grep -E '^(stream|stretch)' "$live_dir/raw-gaps.txt" | cut -c1-300)
}

# meeting_of_the_sitting: the 20 minutes that the release candidate records on its owner's Mac, first here and
# alone (--sitting, about 25 minutes): the same quiet tone and no call app, the same presses, the same reader.
# Beside it, from before its recording to after it, the program that listens (`meet hold`), to say who lost what is
# missing (rig/live/whose.py). It opens once and never again: a new recording may bring dead ones back. Without it
# there is no meeting. The voice is at 2000 Hz, which the tone's pitch never crosses.
meeting_of_the_sitting() {
  local from began player one voice=2000
  live_begin real-sitting 2000 || return
  live_raw="$live_dir/raw"
  mkdir -p "$live_raw"
  # shellcheck disable=SC2034 # read by real_gesture, for this run alone
  RIG_GESTURE=$gesture
  front
  if HYPERME_NO_WALKTHROUGH=1 start_app real-sitting "$(live_scenario)"; then
    sleep "$SETTLED_S"
    live_speak "$voice"
    bash "$root/rig/live/candidate-tone.sh" build "$live_dir/tone" >> "$live_dir/tools.txt" 2>&1
    bash "$root/rig/live/candidate-tone.sh" play "$live_dir/tone" >> "$live_dir/tools.txt" 2>&1 &
    player=$!
    until_n 10 grep -qs '"ev":"made"' "$live_dir/tone/tone.jsonl" || say "#   sitting: the tone does not play"
    if live_hold 1500; then began=$(date +%s); fi
    from=$(live_now)
    if [ -n "${began:-}" ] && live_yes; then echo yes > "$live_dir/started"; fi
    live_look started
    # Past 20 minutes of the tone, so "Still in the meeting?" is answered twice, as its owner does.
    live_keep_going "$(awk -v f="$from" 'BEGIN { print f + 1245 }')" || say "#   sitting: the meeting ended by itself"
    live_stretch recording "$from"
    meet_sign_press Stop || say "#   sitting: Stop could not be pressed"
    until_n 60 meet_is '.recording == false and .meeting == null' || say "#   sitting: the meeting did not close"
    live_held
    python3 -I "$root/rig/live/candidate.py" "$data_dir/meetings" "${began:-0}" "$((${began:-0} + 60))" "$live_dir/tone/tone.jsonl" \
      "$live_dir/logs/warnings.log" 20 > "$live_dir/candidate.json" 2>> "$live_dir/tools.txt"
    echo $? > "$live_dir/candidate-status.txt"
    # The marks of the proof that opening a torn recording again helps. They change no verdict.
    jq -er '.proof[]' "$live_dir/candidate.json" > "$live_dir/candidate.txt" 2>> "$live_dir/tools.txt" || echo "MARKS OF THE PROOF: NO ANSWER: the reader said none" > "$live_dir/candidate.txt"
    while read -r one; do say "#   $one"; done < <(cut -c1-400 "$live_dir/candidate.txt")
    python3 -I "$root/rig/live/whose.py" "$data_dir/meetings" "$live_dir/candidate.json" "$live_dir/tone/tone.jsonl" \
      "$live_dir/logs/warnings.log" "$live_dir/held" "$live_dir/held.jsonl" "$voice" "$live_dir/whose.json" > "$live_dir/whose.txt" 2>> "$live_dir/tools.txt" \
      || say "#   sitting: who lost it was not measured"
    while read -r one; do say "#   $one"; done < <(grep -v '^ ' "$live_dir/whose.txt" | cut -c1-400)
    # Only made-up tones are in them, and FLAC loses nothing. No data folder but this run's own, with one meeting.
    mkdir -p "$live_dir/kept"
    for one in "$data_dir"/meetings/*/{them,me}.wav "$live_dir"/held/*.wav; do
      afconvert -f flac -d flac "$one" "$live_dir/kept/$(basename "$one" .wav).flac" 2>> "$live_dir/tools.txt" || cp "$one" "$live_dir/kept/" 2>> "$live_dir/tools.txt"
    done
    cp "$live_dir/tone/tone.jsonl" "$live_dir/tone.jsonl"
    bash "$root/rig/live/candidate-tone.sh" stop "$live_dir/tone" >> "$live_dir/tools.txt" 2>&1
    wait "$player"
  else
    say "#   real sitting: $(live_not_started)"
  fi
  unset RIG_GESTURE
  live_look end
  stop
  live_raw_kept
  live_raw=""
  live_end
}

# meeting_within_budgets: AC-15, about 30 minutes, on its own (--meeting-budgets).
meeting_within_budgets() {
  local from whole=no
  live_begin real-budgets 2700 || return
  # shellcheck disable=SC2034 # read by real_gesture, for this run alone
  RIG_GESTURE=$gesture
  mkdir -p "$work/run3"
  front
  if HYPERME_NO_WALKTHROUGH=1 start_app real-budgets "$(live_scenario)"; then
    sleep 60
    presence key || true
    front
    live_speak "$LIVE_ME"
    live_times before
    sleep 30
    live_memory idle
    live_cpu idle
    live_call_on
    sleep 1
    from=$(live_now)
    if live_yes; then echo yes > "$live_dir/started"; fi
    # A hang-up that is answered: nobody has spoken, which would end it at 5 minutes.
    sleep 10
    live_call_off
    until_n 10 meet_is '.card == "CallEnded"' && live_press_keep_going
    live_call_on
    if live_keep_going "$(awk -v f="$from" 'BEGIN { print f + 300 }')"; then
      live_memory minute-5
      live_cpu inside
      front
      live_times inside
      if live_keep_going "$(awk -v f="$from" 'BEGIN { print f + 1200 }')"; then whole=yes; fi
      live_memory minute-20
    fi
    live_stretch recording "$from"
    # Nearly all of it: the witness must have seen the streams for as long.
    if ! jq -e '.open > 1190' "$live_dir/recording.json" > /dev/null 2>&1; then whole="no: $whole, and the witness saw $(jq -r .open "$live_dir/recording.json" 2> /dev/null) s"; fi
    echo "$whole" > "$live_dir/whole"
    live_call_off
    until_n 60 meet_is '.recording == false and .meeting == null' || say "#   real budgets: the meeting did not close"
    sleep 120
    live_memory after
    live_cpu after
    front
    live_times after
  else
    say "#   real budgets: $(live_not_started)"
  fi
  unset RIG_GESTURE
  live_look end
  stop
  live_end
}
