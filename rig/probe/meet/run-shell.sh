#!/bin/bash
# Issue 1630: what a program started from the job's own shell has on a GitHub-hosted Mac runner, as the
# live job starts HyperMe. Started by .github/workflows/rig-probe.yml. Never on a person's Mac: it
# installs sound drivers, restarts the sound daemon and locks the screen (rig/probe/guard.sh).
#
#   rig/probe/meet/run-shell.sh OUT
#
# 1. Does it hear system sound with nothing written to TCC.db? A tone of 440 Hz is what the Mac plays
#    and one of 880 Hz goes into the microphone. Levels only: no sound is kept.
# 2. Does a real lock of the screen reach it by the event HyperMe listens to?
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=rig/probe/guard.sh
. "$here/../guard.sh" || exit 2
rig_hosted_guard run-shell.sh

out="${1:?usage: run-shell.sh OUT}"
mkdir -p "$out/bin"
out="$(cd "$out" && pwd)"
bin="$out/bin"
{ sw_vers; sysctl -n hw.model; echo "image=${ImageOS:-} ${ImageVersion:-}"; } 2>&1 | tee "$out/runner.txt"
swiftc -O -swift-version 5 -target arm64-apple-macosx26.0 "$here/Meet.swift" -o "$bin/meet" || exit 1
swiftc -O -swift-version 5 "$here/Leave.swift" -o "$bin/leave" || exit 1

brew install --cask blackhole-2ch blackhole-16ch 2>&1 | tail -n 3
brew list --cask --versions blackhole-2ch blackhole-16ch | tee "$out/drivers.txt"
sudo killall coreaudiod
sleep 5
"$bin/meet" default out "BlackHole 2ch"
"$bin/meet" default in "BlackHole 16ch"
"$bin/meet" devices > "$out/devices.jsonl"
echo "== who has system sound and the microphone, before anything here asks"
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" \
  "select service, client, client_type, auth_value from access where service in ('kTCCServiceAudioCapture', 'kTCCServiceMicrophone');" | tee "$out/tcc.txt"

"$bin/meet" call --tone 440 --secs 70 > "$out/them.jsonl" &
"$bin/meet" call --tone 880 --device "BlackHole 16ch" --secs 70 > "$out/me.jsonl" &
me=$!
sleep 3
since=$(date "+%Y-%m-%d %H:%M:%S")
"$bin/meet" record --mic --tap --secs 30 --skip "$me" > "$out/record.jsonl" 2>&1 &
recorder=$!
sleep 20
screencapture -x "$out/asking.png"
osascript -e 'tell application "System Events" to tell process "UserNotificationCenter" to get {value of every static text, name of every button} of every window' > "$out/question.txt" 2>&1
# With its question open, the start waits 90 s.
for _ in $(seq 1 40); do kill -0 "$recorder" 2> /dev/null || break; sleep 1; done
kill "$recorder" 2> /dev/null
echo "== whom macOS asks for"
/usr/bin/log show --start "$since" --style compact --predicate 'subsystem == "com.apple.TCC" AND eventMessage CONTAINS "AudioCapture"' 2> /dev/null | head -n 40 | tee "$out/tcc-log.txt"

echo "== a real lock"
"$bin/leave" 40 > "$out/leave.jsonl" 2>&1 &
leaving=$!
sleep 5
osascript -e 'tell application "System Events" to key code 12 using {control down, command down}' 2>&1
sleep 5
screencapture -x "$out/locked.png"
wait "$leaving"

{
  echo "## A program of the job's shell (issue 1630)"
  echo
  # The loudest second of each side; silence is under -100.
  for side in mic tap; do
    echo "- $side, loudest second: $(jq -s -r --arg s "$side" '[.[] | select(.ev == "level" and .side == $s) | .db] | max // "no level at all"' "$out/record.jsonl" 2> /dev/null || echo "not readable") dB"
  done
  echo "- question on the screen: $(tr '\n' ' ' < "$out/question.txt" | cut -c1-300)"
  echo "- the lock's event: $(grep -c '"ev":"locked"' "$out/leave.jsonl")"
  echo "- drivers: $(tr '\n' ' ' < "$out/drivers.txt")"
} | tee "$out/summary.md"
