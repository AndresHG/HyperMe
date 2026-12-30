#!/bin/bash
# Offline tests of the sitting's 20 minutes (issue 1630): rig/live/candidate.py on made-up files, and
# rig/live/candidate-tone.sh with a made-up player. No sound, no app, no permission, no window.
#   bash scripts/test-candidate-sitting.sh
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd -P)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
total=0
pass() { echo "ok $1"; }
fail() { echo "not ok $1"; total=$((total + 1)); }

# made_up <folder>: a meeting of 60 s that began at 1000 s of the wall clock, with the variables of `reads`.
made_up() {
  mkdir -p "$1"
  python3 -I - "$1" << 'PY'
import array, json, math, os, random, sys, wave
d, env = sys.argv[1], os.environ.get
def spans(name): return [tuple(map(float, x.split("-"))) for x in env(name, "").split()]
rate, secs = 16000, float(env("SECS", 60))
random.seed(1)
holes, cuts, loud, faint = spans("HOLES"), [float(x) for x in env("CUTS", "").split()], spans("LOUD"), spans("FAINT")
def them(i):
    t = i / rate
    if any(a <= t < b for a, b in holes): return 0
    # A cut: what follows is the tone of 20 ms later, with no zeros.
    s = 0 if any(a <= t < b for a, b in faint) else 328 * math.sin(2 * math.pi * 440 * (t + .0203 * sum(t >= c for c in cuts)))
    if any(a <= t < b for a, b in loud): s += 9000 * math.sin(2 * math.pi * 1000 * t)
    return round(s) or (1 if any(a <= t < b for a, b in faint) else 0)
mine = spans("ME_HOLES")
def me(i): return 0 if any(a <= i / rate < b for a, b in mine) else random.choice((-9, -4, 3, 7))
for name, f, n in (("them", them, secs), ("me", me, float(env("ME_SECS", secs)))):
    with wave.open(f"{d}/{name}.wav", "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(int(env("RATE", rate)))
        w.writeframes(array.array("h", (f(i) for i in range(int(n * rate)))).tobytes())
# The tone's program began 5 s before, at 95 of its clock, and stands still where TONE_STILL says.
still, frames, begun, stop = spans("TONE_STILL"), 0, -5, float(env("TONE_ENDS", 70))
with open(f"{d}/tone.jsonl", "w") as f:
    f.write(json.dumps({"ev": "tone", "pid": 1, "t": .1, "zero": 95.0}) + "\n")
    for n in range(1, int(stop - begun)):
        t = begun + n
        frames += 48000 * (1 - sum(max(0, min(b, t) - max(a, t - 1)) for a, b in still))
        f.write(json.dumps({"ev": "made", "t": n, "frames": round(frames)}) + "\n")
# HyperMe's clock is at 7100 when the meeting begins.
with open(f"{d}/warnings.log", "w") as f:
    f.write("900000\tWARN\thyperme::x\tmeetings: the red sign is not on the screen; red icon: true\n")
    f.write("1010000\tWARN\thyperme::x\tprivate words of something else\n")
    for x in env("SWAPS", "").split():
        at, ms, opened = map(float, x.split(":"))
        f.write(f"{(1000 + opened) * 1000:.0f}\tWARN\thyperme_platform::meeting_capture\tmeeting: the others' recording went silent after a break of {ms:.0f} ms at {(7100 + at) * 1000:.0f}, opening it again at {(7100 + opened) * 1000:.0f}, {(opened - at) * 1000:.0f} ms not heard so far\n")
    if env("SIGN"): f.write(f"{(1000 + float(env('SIGN'))) * 1000:.0f}\tWARN\thyperme::x\tmeetings: the red sign is not on the screen; red icon: true\n")
PY
}
# reads <verdict> <name> [VARIABLE=value…] [-- <change>]: what the reader says of that recording. The change is shell,
# run in its folder.
reads() {
  local want=$1 name=$2 d="$scratch/case" got
  shift 2
  rm -rf "$d"
  local vars=()
  while [ $# -gt 0 ] && [ "$1" != -- ]; do vars+=("$1"); shift; done
  (for v in ${vars[@]+"${vars[@]}"}; do export "${v?}"; done; made_up "$d") || { fail "$name (not made)"; return; }
  if [ "${1:-}" = -- ]; then (cd "$d" && eval "$2"); fi
  got=$(python3 -I - "$root" "$d" 2>&1 << 'PY'
import json, sys
sys.path.insert(0, sys.argv[1] + "/rig/live")
import candidate
d = sys.argv[2]
found = candidate.judge(f"{d}/them.wav", f"{d}/me.wav", 1000.0, f"{d}/tone.jsonl", f"{d}/warnings.log", 900.0, -6100.0, 440, 0.9)
print(candidate.told(found)[0], json.dumps(found))
PY
  )
  case "$got" in
    *"private words"*) fail "$name (it told a line that is not of meetings)" ;;
    "$want {"*) pass "$name"; said=${got#"$want "} ;;
    *) fail "$name (wanted $want: ${got:0:600})" ;;
  esac
}
# says <jq condition> <name>: something more of the last one.
says() { if jq -e "$1" <<< "$said" > /dev/null; then pass "$2"; else fail "$2 ($said)"; fi; }
said="{}"

reads WHOLE "a whole recording"
says '.small.count == 0 and .other_sound == 0 and .repaired == [] and .lines == []' "  with no break, and no line of before it"
reads WHOLE "a start of 2 s without sound" HOLES=0-2
says '.heard.from == 2' "  told"
reads WHOLE "a break of 90 ms passes" HOLES=20-20.09
says '.small.count == 1 and .small.at_most_ms > 85 and .small.at_most_ms < 95' "  told, with its length"
reads "NOT WHOLE" "a break of 110 ms does not" HOLES=20-20.11
reads WHOLE "two cuts with no zeros pass" "CUTS=20.4 30.7"
says '.small.count == 2 and .small.at_most_ms == 100' "  each counted as the 50 ms it may hide"
reads WHOLE "a cut on a whole second is seen too" CUTS=20
says '.small.count == 1' "  and counted"
reads "NOT MEASURED" "breaks over 1 % in all" "HOLES=10-10.09 15-15.09 20-20.09 25-25.09 30-30.09 35-35.09 40-40.09"
reads REPAIRED "a death that HyperMe repaired" HOLES=20-20.8 SWAPS=20:27:20.7
says '.repaired == [[20.0, 20.8]] and (.lines | length) == 1' "  told, with its line"
reads "NOT WHOLE" "a hole of the same length with no opening again" HOLES=20-20.8
reads "NOT WHOLE" "one repair does not excuse another hole" "HOLES=20-20.8 40-40.8" SWAPS=20:27:20.7
reads "NOT WHOLE" "an opening again elsewhere excuses nothing" HOLES=20-20.8 SWAPS=40:27:40.7
reads "NOT WHOLE" "an opening again where nothing was lost" SWAPS=20:27:20.7
reads "NOT WHOLE" "back after 2.5 s is too late" HOLES=20-22.5 SWAPS=20:27:20.7
reads "NOT WHOLE" "a loss for good" HOLES=20-60
reads "NOT WHOLE" "a loss for good that was opened again" HOLES=20-60 SWAPS=20:27:20.7
reads "NOT WHOLE" "a loss in the last second" HOLES=59.5-60
reads "NOT WHOLE" "never a sound" HOLES=0-60
reads "NOT WHOLE" "a stretch that is not zeros and has no tone" FAINT=20-21
reads "NOT MEASURED" "a hole that the tone's own program made" HOLES=20-20.8 TONE_STILL=20-20.8
reads "NOT WHOLE" "another hole is not the tone's for that" "HOLES=20-20.8 40-40.8" TONE_STILL=20-20.8
reads "NOT MEASURED" "a tone that ended early" TONE_ENDS=40
reads "NOT MEASURED" "no count of the tone" -- ': > tone.jsonl'
reads WHOLE "a short sound of the Mac beside the tone" LOUD=20-20.3
says '.other_sound > 0.2 and .other_sound < 0.6' "  told"
reads WHOLE "a loud one does not hide a cut elsewhere" LOUD=20-20.3 CUTS=40.4
says '.small.count == 1' "  which is counted"
reads "NOT MEASURED" "another sound for long" LOUD=20-24
reads "NOT WHOLE" "the user's side with nothing for a second" ME_HOLES=20-21
reads WHOLE "the user's side that begins after 1 s" ME_HOLES=0-1
reads "NOT WHOLE" "a user's side that never was" ME_HOLES=0-60
reads "NOT WHOLE" "files of different lengths" ME_SECS=59.5
reads WHOLE "files 50 ms apart" ME_SECS=59.95
reads "NOT WHOLE" "a second without the sign" SIGN=30
reads WHOLE "the sign gone after the meeting" SIGN=70
reads "NOT MEASURED" "no log of HyperMe's" -- 'rm warnings.log'
reads "NOT MEASURED" "a log begun anew meanwhile" -- ': > warnings.log.1'
reads WHOLE "a log begun anew long ago" -- ': > warnings.log.1; touch -t 197001010005 warnings.log.1'

# The whole command, on a meetings folder: it finds the one that began then and opens no other. Only a Mac says when a
# file was made.
if [ "$(uname)" = Darwin ]; then
  runs() { # <exit status> <name> <from> <to>
    local got=0
    python3 -I "$root/rig/live/candidate.py" "$scratch/meetings" "$3" "$4" "$scratch/case/tone.jsonl" "$scratch/case/warnings.log" 440 0.9 > "$scratch/said.json" 2> "$scratch/error.txt" || got=$?
    if [ "$got" = "$1" ]; then pass "$2"; else fail "$2 (status $got: $(head -c 400 "$scratch/said.json" "$scratch/error.txt"))"; fi
  }
  rm -rf "$scratch/case" && made_up "$scratch/case"
  mkdir -p "$scratch/meetings/this" "$scratch/meetings/other"
  : > "$scratch/meetings/.DS_Store"
  cp "$scratch/case/them.wav" "$scratch/case/me.wav" "$scratch/meetings/this/"
  # Unreadable: opening it would be an error.
  echo private > "$scratch/meetings/other/me.wav"
  touch -t 202001010000 "$scratch/meetings/other/me.wav"
  chmod 000 "$scratch/meetings/other/me.wav"
  # The tone's program began 5 s before that file was made, by the clock it says it by.
  python3 -I - "$scratch/meetings/this/me.wav" "$scratch/case/tone.jsonl" << 'PY'
import os, sys, time
began = os.stat(sys.argv[1]).st_birthtime - 5 - (time.time() - time.clock_gettime(time.CLOCK_UPTIME_RAW))
said = open(sys.argv[2]).read().replace('"zero": 95.0', f'"zero": {began}')
open(sys.argv[2], "w").write(said)
PY
  now=$(date +%s)
  runs 0 "the meeting that began then is found, and the other is not opened" $((now - 60)) $((now + 60))
  if [ "$(jq -r .meeting "$scratch/said.json")" = this ]; then pass "  by its name"; else fail "  by its name"; fi
  runs 2 "none that began then" $((now - 600)) $((now - 500))
  runs 2 "two that began then" 0 $((now + 60))
fi

# The tone's script, with a player that plays nothing.
# Only on a Mac: elsewhere `ps` does not give a program's whole path.
if [ "$(uname)" = Darwin ]; then
tone() { bash "$root/rig/live/candidate-tone.sh" "$@"; }
player() { # <folder> <what `look` answers with>
  mkdir -p "$1"
  # A program of its own, since `ps` names a script by its interpreter.
  cat > "$scratch/player.c" << 'C'
#include <stdio.h>
#include <string.h>
#include <unistd.h>
int main(int n, char **v) {
  FILE *f = fopen(v[2], "w");
  if (!strcmp(v[1], "look")) { fprintf(f, "{\"ev\":\"not_measured\",\"why\":\"no speakers\"}\n"); return LOOK; }
  fprintf(f, "{\"ev\":\"made\"}\n"); fclose(f);
  sleep(60); return 0;
}
C
  cc -DLOOK="$2" "$scratch/player.c" -o "$1/hyperme-tone"
}
player "$scratch/tone" 0
tone play "$scratch/tone" > "$scratch/tone.txt" 2>&1 &
playing=$!
for _ in $(seq 1 40); do grep -qs PLAYS "$scratch/tone.txt" && break; sleep 0.25; done
if grep -q PLAYS "$scratch/tone.txt"; then pass "the tone plays"; else fail "the tone plays ($(cat "$scratch/tone.txt"))"; fi
got=0; tone play "$scratch/tone" > /dev/null 2>&1 || got=$?
if [ "$got" = 2 ]; then pass "a second start is refused"; else fail "a second start is refused ($got)"; fi
if [ "$(tone stop "$scratch/tone")" = "players still running: 0" ]; then pass "stopped, nothing is left"; else fail "stopped, nothing is left"; fi
wait "$playing"
player "$scratch/ended" 0
bash "$root/rig/live/candidate-tone.sh" play "$scratch/ended" > /dev/null 2>&1 &
playing=$!
for _ in $(seq 1 40); do [ -s "$scratch/ended/tone.jsonl" ] && break; sleep 0.25; done
kill "$playing"; wait "$playing" 2> /dev/null
if ! pgrep -f "$scratch/ended/hyperme-tone" > /dev/null; then pass "it ends with its script"; else fail "it ends with its script"; fi
player "$scratch/headphones" 3
got=0; tone play "$scratch/headphones" > "$scratch/tone.txt" 2>&1 || got=$?
if [ "$got" = 3 ] && [ ! -e "$scratch/headphones/tone.jsonl" ] && grep -q "no speakers" "$scratch/tone.txt"; then pass "another output starts nothing"; else fail "another output starts nothing ($got)"; fi
fi

echo "# $total failed"
[ "$total" -eq 0 ]
