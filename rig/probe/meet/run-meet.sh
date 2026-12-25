#!/bin/bash
# Spec 1293, slice 0, tasks 0.1 to 0.3: system sound, two devices, the witness and Apple's
# recognizer on a GitHub-hosted Mac runner. Started by .github/workflows/rig-probe.yml. Never on a
# person's Mac: it installs sound drivers, restarts the sound daemon and writes TCC.db
# (rig/probe/guard.sh).
#
#   rig/probe/meet/run-meet.sh OUT
#
# Every part runs even when one before it fails. OUT gets each program's own lines (*.jsonl), the
# screen at the moments a question could be open (*.png), the recordings (tones only) and summary.md.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/../guard.sh" || exit 2
rig_hosted_guard run-meet.sh

out="${1:?usage: run-meet.sh OUT}"
mkdir -p "$out/bin"
out="$(cd "$out" && pwd)"
bin="$out/bin"

{ sw_vers; uname -m; csrutil status; echo "image=${ImageOS:-} ${ImageVersion:-}"; xcodebuild -version; } 2>&1 | tee "$out/runner.txt"

echo "== build"
swiftc -O -swift-version 5 -target arm64-apple-macosx26.0 "$here/Meet.swift" -o "$bin/meet" || exit 1

# shellcheck source=rig/probe/meet/lib.sh
. "$here/lib.sh"
for b in witness allowed refused unanswered dictating; do bundle "$b"; done

echo "== Apple's recognizer"
"$bin/meet" assets --secs 1 | tee "$out/assets-before.jsonl"
"$bin/meet" assets --install --secs 480 | tee "$out/assets-after.jsonl"

echo "== two virtual devices: BlackHole 2ch is what the Mac plays, BlackHole 16ch is its microphone"
brew install --cask blackhole-2ch blackhole-16ch 2>&1 | tail -n 3
sudo killall coreaudiod
sleep 5
"$bin/meet" default out "BlackHole 2ch"
"$bin/meet" default in "BlackHole 16ch"
"$bin/meet" devices | tee "$out/devices.jsonl"

echo "== permissions"
for b in allowed refused unanswered dictating; do grant kTCCServiceMicrophone "$b" 2; done
grant kTCCServiceAudioCapture allowed 2
grant kTCCServiceAudioCapture refused 0
sudo killall tccd 2> /dev/null
sleep 2
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "select service, client, auth_value from access where client like 'org.hyperme.rig.%';" | tee "$out/tcc.txt"

echo "== the witness, a program with no permission at all, watches the rest"
start witness witness witness --secs 300
sleep 5
screen witness

# "Them": 440 Hz to what the Mac plays. "Me": 880 Hz into the microphone's device. The recorder
# leaves the second one out, as a person's voice is not something the Mac plays.
"$bin/meet" call --tone 440 --secs 270 > "$out/them.jsonl" &
"$bin/meet" call --tone 880 --device "BlackHole 16ch" --secs 270 > "$out/me.jsonl" &
me=$!
sleep 3
for b in allowed refused; do
  echo "== system sound: $b"
  mkdir -p "$out/$b"
  start "$b" "$b" record --mic --tap --secs 20 --out "$out/$b" --skip "$me"
  sleep 12
  screen "$b"
  sleep 14
done
echo "== system sound: no answer"
mkdir -p "$out/unanswered"
start unanswered unanswered record --mic --tap --secs 40 --out "$out/unanswered" --skip "$me"
sleep 15
screen unanswered
echo "== with that question open: another program, already allowed, opens the microphone; is it kept waiting?"
start allowed beside-tap-question record --mic --secs 12
sleep 34
clear_questions
echo "== the same, in the program that asked: a dictation begun 5 s after the question"
start dictating dictating record --tap --mic-at 5 --secs 30 --skip "$me"
sleep 20
screen dictating
sleep 16
clear_questions
echo "== a stand-in for a call lets the microphone go for 5 s and takes it again"
"$bin/meet" call --mic --tone 330 --secs 20 --mute-at 7 --mute-for 5 > "$out/call.jsonl"
sleep 3

echo "== answers"
python3 -I "$here/summary.py" "$out" | tee "$out/summary.md"
