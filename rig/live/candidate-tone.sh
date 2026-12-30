#!/bin/bash
# Issue 1630: the quiet, invented tone that stands for the others while the release candidate records 20 minutes.
#   bash rig/live/candidate-tone.sh build FOLDER   compiles the player into FOLDER; starts nothing
#   bash rig/live/candidate-tone.sh look FOLDER    whether the Mac's sound goes to its own speakers; starts nothing
#   bash rig/live/candidate-tone.sh play FOLDER    plays until it is stopped: once for each FOLDER
#   bash rig/live/candidate-tone.sh stop FOLDER    ends it, from anywhere
# 400 Hz, rising by 0.6 Hz a second, at 1 % of full scale (rig/live/Tone.swift). It opens no microphone and no recording, so macOS asks nothing, and it changes no
# volume, output or setting. It ends with this script, when it is stopped, and by itself after 28 minutes; what it
# made each second is in FOLDER/tone.jsonl, for rig/live/candidate.py.
set -uo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd -P)
[ $# = 2 ] || { sed -n 3,6p "$0"; exit 1; }
mkdir -p "$2" && dir=$(cd "$2" && pwd -P) || exit 1
player="$dir/hyperme-tone"
# By its full path, which holds this FOLDER: nothing else can match.
pids() { ps -axo pid=,comm= | awk -v exe="$player" '{ p = $1; $1 = ""; sub(/^ /, ""); if ($0 == exe) print p }'; }
end_all() {
  local p
  for p in $(pids); do kill "$p" 2> /dev/null; done
  for _ in $(seq 1 20); do [ -n "$(pids)" ] || return 0; sleep 0.25; done
  for p in $(pids); do kill -9 "$p" 2> /dev/null; done
}
case "$1" in
  build)
    swiftc -O -swift-version 5 -target arm64-apple-macosx26.0 "$root/rig/live/Tone.swift" -o "$player" 2> "$dir/build.txt" \
      || { tail -5 "$dir/build.txt"; exit 1; }
    echo built ;;
  look) "$player" look "$dir/look.jsonl"; code=$?; cat "$dir/look.jsonl"; exit "$code" ;;
  play)
    [ -x "$player" ] || { echo "build it first"; exit 1; }
    "$player" look "$dir/look.jsonl" || { echo "NOT STARTED: $(sed -n 's/.*"why":"\([^"]*\)".*/\1/p' "$dir/look.jsonl")"; exit 3; }
    # Made with one step, so that a second start cannot write over the first one's count.
    mkdir "$dir/played" 2> /dev/null || { echo "REFUSED: it has played once already"; exit 2; }
    trap end_all EXIT
    trap 'exit 130' INT TERM HUP
    "$player" play "$dir/tone.jsonl" < /dev/null > /dev/null 2>&1 &
    for _ in $(seq 1 20); do grep -qs '"ev":"made"' "$dir/tone.jsonl" && break; sleep 0.25; done
    grep -qs '"ev":"made"' "$dir/tone.jsonl" || { echo "NOT STARTED: no tone"; exit 3; }
    echo "THE TONE PLAYS"
    wait
    echo "the tone has ended" ;;
  stop) end_all; echo "players still running: $(pids | grep -c .)" ;;
  *) exit 1 ;;
esac
