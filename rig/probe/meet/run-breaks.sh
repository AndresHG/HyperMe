#!/bin/bash
# Spec 1293, slice 0, task 0.5: a recording that is killed, whose output device changes and goes
# away, and with the screen locked. What is on disk and which side goes on. Runs last, since it
# breaks things. Only on a GitHub-hosted Mac runner (rig/probe/guard.sh).
#
#   rig/probe/meet/run-breaks.sh OUT
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/../guard.sh" || exit 2
rig_hosted_guard run-breaks.sh
out="$(cd "${1:?usage: run-breaks.sh OUT}" && pwd)"
bin="$out/bin"
# shellcheck source=rig/probe/meet/lib.sh
. "$here/lib.sh"

mark() { python3 -c 'import json,sys,time;print(json.dumps({"ev":"mark","t":round(time.clock_gettime(time.CLOCK_UPTIME_RAW),3),"what":sys.argv[1]}))' "$1" >> "$out/marks.jsonl"; }
tones() { # seconds
  "$bin/meet" call --tone 440 --secs "$1" > /dev/null &
  "$bin/meet" call --tone 880 --device "BlackHole 16ch" --secs "$1" >> "$out/break-me.jsonl" &
}

clear_questions
echo "== killed after 10 s, and asked to stop after 10 s"
tones 45
for signal in KILL TERM; do
  mkdir -p "$out/break-$signal"
  start allowed "break-$signal" record --mic --tap --secs 60 --out "$out/break-$signal"
  sleep 14
  pkill "-$signal" -f "allowed.app/Contents/MacOS/allowed"
  sleep 3
  ls -l "$out/break-$signal"
done

echo "== the output changes to another device, comes back, then its driver is taken away"
tones 100
mkdir -p "$out/break-device"
start allowed break-device record --mic --tap --secs 85 --out "$out/break-device"
sleep 12
mark "output changed"
"$bin/meet" default out "Null Audio"
sleep 12
mark "output changed back"
"$bin/meet" default out "BlackHole 2ch"
sleep 12
mark "sound service restarted, output device removed"
sudo rm -rf "/Library/Audio/Plug-Ins/HAL/BlackHole2ch.driver"
sudo killall coreaudiod
sleep 45
echo "== the screen locks: last, since nobody here knows how to unlock it"
"$bin/meet" default out "Null Audio"
"$bin/meet" default in "BlackHole 16ch"
tones 40
mkdir -p "$out/break-lock"
start allowed break-lock record --mic --tap --secs 30 --out "$out/break-lock"
sleep 12
mark "screen locked"
osascript -e 'tell application "System Events" to key code 12 using {control down, command down}' 2>&1
sleep 5
screen locked
sleep 18
{ echo; python3 -I "$here/breaks.py" "$out"; } | tee -a "$out/summary.md"
