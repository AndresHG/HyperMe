#!/bin/bash
# shellcheck disable=SC2154 # the caller sets the run's variables (work, root, gesture, flog, pid)
# Issue 1630: spec 1293's live checks with macOS's own streams (`real_streams`), sourced by
# scripts/rig-live.sh. A tone stands for each side: 440 Hz is what the call app plays, 880 Hz goes into
# the microphone. What HyperMe has open is asked of an outside witness, and what it kept is read from its
# files. No sound leaves the Mac: only streams.py's and tones.py's numbers do.
#
# The verdicts read the files of one folder, so scripts/test-rig-live.sh proves each one offline:
#   nothing_before_yes_verdict, own_file_verdict, dictation_inside_verdict, after_hang_up_verdict,
#   killed_recording_verdict
#
# A check whose instrument did not work is not measured (3), which is not green.

LIVE_ME=880
LIVE_THEM=440
# After the hang-up each side has another tone: what is said then is known by it.
LIVE_ME_LATE=1320
LIVE_THEM_LATE=660

# live_open <file>: the seconds HyperMe had a stream open in that stretch, or empty when the witness did not
# see the call app's own stream meanwhile, which it must for its "none" to count.
live_open() { jq -er 'select(.others | length > 0) | .open | numbers' "$1" 2> /dev/null; }
# live_none <folder> <stretch> <what>: none at all.
live_none() {
  local got
  got=$(live_open "$1/$2.json")
  if [ -z "$got" ]; then echo "$3: the witness saw no stream of the call app either, so it proves nothing: '$(head -c 200 "$1/$2.json" 2> /dev/null)'"; return 1; fi
  if awk -v g="$got" 'BEGIN { exit !(g != 0) }'; then echo "$3: HyperMe had a stream open for $got s"; return 1; fi
}
# live_tone <file> <hz|other>: one digit for each second of that side, 1 with the tone.
live_tone() { jq -er --arg t "$2" 'if $t == "other" then .other else .with[$t] end' "$1" 2> /dev/null; }
# live_recorded <folder>: whether the recording itself worked, without which nothing is proven by an absence.
live_recorded() {
  local got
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
  local d=$1 bad=0 n own not got
  live_recorded "$d" || return $?
  [ -e "$d/own-sound" ] || { echo "not measured: the witness saw no sound of HyperMe's own, so its absence proves nothing"; return 3; }
  for n in me them; do
    if [ "$n" = me ]; then own=$LIVE_ME not=$LIVE_THEM; else own=$LIVE_THEM not=$LIVE_ME; fi
    got=$(live_tone "$d/$n.json" "$own")
    if ! [[ "$got" =~ ^0{0,3}1.*10{0,2}$ ]]; then echo "$n: its own tone is not there from start to end: '$got'"; bad=1; fi
    for not in "$not" other; do
      got=$(live_tone "$d/$n.json" "$not")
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
  local d=$1 bad=0 got
  live_recorded "$d" || return $?
  grep -qx true "$d/mute-without.txt" 2> /dev/null || { echo "not measured: a dictation with no meeting did not mute the Mac either"; return 3; }
  if ! grep -qx pasted "$d/dictated.txt" 2> /dev/null; then echo "the dictation was not pasted: '$(cat "$d/dictated.txt" 2> /dev/null)'"; bad=1; fi
  if [ "$(grep -cx false "$d/mute-inside.txt" 2> /dev/null)" -lt 5 ] 2> /dev/null || grep -qvx false "$d/mute-inside.txt"; then
    echo "the call's sound was muted, or was not looked at: $(sort "$d/mute-inside.txt" 2> /dev/null | uniq -c | tr -s ' \n' ' ')"
    bad=1
  fi
  got=$(live_tone "$d/me.json" "$LIVE_ME")
  if ! [[ "$got" =~ ^0{0,3}1{5,}0{4,9}1{3,}0{0,2}$ ]]; then echo "the user's side does not leave out the dictation, and that alone: '$got'"; bad=1; fi
  got=$(live_tone "$d/them.json" "$LIVE_THEM")
  if ! [[ "$got" =~ ^0{0,3}1{14,}0{0,2}$ ]]; then echo "the call's side did not go on through it: '$got'"; bad=1; fi
  return "$bad"
}

# AC-6 (R-12, R-13): the call app hangs up: Call ended comes, and with no answer there is no stream from
# second 32 on; what was said after the hang-up is in no file.
after_hang_up_verdict() {
  local d=$1 bad=0 n hz got
  live_recorded "$d" || return $?
  [ -e "$d/ended-card" ] || { echo "no Call ended after the hang-up"; bad=1; }
  live_none "$d" after-32 "32 s after the hang-up" || bad=1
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
killed_recording_verdict() {
  local d=$1 bad=0 n got
  live_recorded "$d" || return $?
  for n in killed held; do
    got=$(jq -er .open "$d/$n-before.json" 2> /dev/null)
    if ! awk -v g="${got:-0}" 'BEGIN { exit !(g > 1) }'; then echo "$n: it was not recording before: '$(head -c 200 "$d/$n-before.json" 2> /dev/null)'"; bad=1; fi
  done
  live_none "$d" killed-after "2 s after it was killed" || bad=1
  live_none "$d" held-after "7 s after its loop stood still" || bad=1
  return "$bad"
}

# --- The run ----------------------------------------------------------------------------------------

live_now() { python3 -I "$root/rig/live/streams.py" now; }
# live_stretch <name> <from> [to]: what the witness saw of HyperMe in that stretch, by default until now.
live_stretch() { python3 -I "$root/rig/live/streams.py" "$live_dir/witness.jsonl" "$pid" "$2" "${3:-$(live_now)}" > "$live_dir/$1.json" 2>> "$live_dir/tools.txt"; }
live_tones() { python3 -I "$root/rig/live/tones.py" "$1" "$LIVE_ME" "$LIVE_THEM" "$LIVE_ME_LATE" "$LIVE_THEM_LATE" 2>> "$live_dir/tools.txt"; }
live_kept() { echo "$(meet_files) $(task_db 'SELECT count(*) FROM meeting')"; }
# live_call_on: a call in the owner's browser: it holds the microphone and plays the call's tone.
live_call_on() {
  "$live_dir/Call.app/Contents/MacOS/Call" call --mic --tone "$LIVE_THEM" --secs 600 >> "$live_dir/call.jsonl" 2>&1 &
  live_call=$!
}
live_call_off() { [ -n "$live_call" ] && kill "$live_call" 2> /dev/null && wait "$live_call" 2> /dev/null; live_call=""; }
# live_speak <hz>: that tone into the microphone, until the next.
live_speak() {
  [ -n "$live_voice" ] && kill "$live_voice" 2> /dev/null && wait "$live_voice" 2> /dev/null
  live_voice=""
  [ -n "${1:-}" ] || return 0
  # shellcheck disable=SC2086 # the channel is two words, or none
  "$live_dir/meet" call --tone "$1" --device "BlackHole 16ch" $LIVE_VOICE_CHANNEL --secs 600 >> "$live_dir/voice.jsonl" 2>&1 &
  live_voice=$!
}
# On one channel of the 16, so that the tap of every other program does not take it (the probe of #1630).
LIVE_VOICE_CHANNEL="--channel 3"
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
  until_n 20 live_dictated || say "#   real streams: no dictation 20 s after the press"
  outcome_of_newest > "$2" 2>&1 || true
}
live_recording() { meet_is '.recording and .state == "Recording"'; }
# live_yes: "Start meeting", its card and a yes.
live_yes() {
  meet start > /dev/null && until_n 10 meet_card_up && meet_answer Transcribe && until_n 10 live_recording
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

# meetings_with_real_streams: AC-3, AC-35, AC-14, AC-6 and AC-9 in two starts, about 5 minutes. Last in
# the run: it takes the sound devices for itself, and gives them back.
meetings_with_real_streams() {
  local yes hang from id input n
  live_dir="$work/real-streams" live_call="" live_voice="" live_witness=""
  data_dir="$live_dir/data"
  mkdir -p "$live_dir/Call.app/Contents/MacOS"
  if ! swiftc -O -swift-version 5 -target arm64-apple-macosx26.0 "$root/rig/probe/meet/Meet.swift" -o "$live_dir/meet" 2> "$live_dir/meet-build.txt"; then
    say "#   rig/probe/meet/Meet.swift did not compile; no meeting with real streams"
    return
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
  input=$(SwitchAudioSource -c -t input 2> /dev/null)
  if ! SwitchAudioSource -t input -s "BlackHole 16ch" > /dev/null 2>&1; then
    say "#   there is no BlackHole 16ch; no meeting with real streams"
    return
  fi
  "$live_dir/meet" witness --secs 900 > "$live_dir/witness.jsonl" 2>> "$live_dir/tools.txt" &
  live_witness=$!
  front
  if HYPERME_NO_WALKTHROUGH=1 start_app real-streams "$(live_scenario)"; then
    sleep "$SETTLED_S" # #1221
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
    yes=$(live_now)
    if live_yes; then echo yes > "$live_dir/started"; fi
    id=$(meet_now .meeting)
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

    # Its loop held for 12 s: the streams close by themselves.
    live_speak "$LIVE_ME"
    live_call_on
    sleep 1
    from=$(live_now)
    if live_yes; then
      sleep 4
      live_stretch held-before "$from"
      from=$(live_now)
      meet loop/holds > /dev/null
      # The hold is of 12 s and begins within one turn of the loop.
      sleep 11
      live_stretch held-after "$(awk -v f="$from" 'BEGIN { print f + 7 }')"
    fi
    sleep 4
    stop

    # Killed while it records.
    if HYPERME_NO_WALKTHROUGH=1 start_app real-streams-killed "$(live_scenario)"; then
      sleep "$SETTLED_S"
      from=$(live_now)
      if live_yes; then
        sleep 4
        live_stretch killed-before "$from"
        from=$(live_now)
        kill -9 "$pid"
        wait "$pid" 2> /dev/null
        sleep 7
        live_stretch killed-after "$(awk -v f="$from" 'BEGIN { print f + 2 }')"
      fi
    fi
  else
    say "#   real streams: the rig build's driver did not answer in 60 s"
  fi
  stop
  live_call_off
  live_speak
  kill "$live_witness" 2> /dev/null
  [ -n "$input" ] && SwitchAudioSource -t input -s "$input" > /dev/null 2>&1
  data_dir=""
}
