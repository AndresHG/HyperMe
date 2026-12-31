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
holes, loud, faint, noise = spans("HOLES"), spans("LOUD"), spans("FAINT"), spans("NOISE")
# TORN: noise, with 6 ms of zeros every 57.
other, torn = spans("OTHER"), spans("TORN")
# RIPPED: the tone with RIP_MS of zeros in every block of 10.67 ms, as macOS tears a recording.
ripped, rip = spans("RIPPED"), float(env("RIP_MS", 3.5)) / 1000
# <at>:<seconds> cut out, and nothing put in its place; <at>:-<seconds> comes twice.
cuts = [tuple(map(float, x.split(":"))) for x in env("CUTS", "").split()]
def turns(own): return 400 * own + .3 * own * own
def within(some, t): return any(a <= t < b for a, b in some)
still, stop = spans("TONE_STILL"), float(env("TONE_ENDS", 70))
begun = float(env("TONE_BEGINS", -5))
# FAST: how much faster than the clock the tone plays.
def own(t): return (t - begun - sum(max(0, min(b, t) - a) for a, b in still)) * (1 + float(env("FAST", 0)))
def them(i):
    t = i / rate
    if within(holes, t) or (within(torn, t) and t % .057 < .006): return 0
    if any(a <= t < b and (t - a) % (512 / 48000) < rip for a, b in ripped): return 0
    s = 328 * math.sin(2 * math.pi * (turns(own(t + sum(c for at, c in cuts if t >= at))) % 1))
    if within(other, t): s = 328 * math.sin(2 * math.pi * 1000 * t)
    if within(faint, t): s = random.choice((-2, 1, 2))
    if within(noise + torn, t): s = random.uniform(-900, 900)
    if within(loud, t): s += 9000 * math.sin(2 * math.pi * 1000 * t)
    return round(s) or (1 if within(faint, t) else 0)
mine, every = spans("ME_HOLES"), float(env("ME_EVERY", 0))
def me(i): return 0 if within(mine, i / rate) or i % 3200 < every * 16 else random.choice((-9, -4, 3, 7))
for name, f, n in (("them", them, secs), ("me", me, secs - float(env("ME_LESS", .2)))):
    with wave.open(f"{d}/{name}.wav", "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(int(env("RATE", rate)))
        w.writeframes(array.array("h", (f(i) for i in range(round(n * rate)))).tobytes())
# The tone's program began 5 s before, at 95 of its clock, and stands still where TONE_STILL says.
with open(f"{d}/tone.jsonl", "w") as f:
    f.write(json.dumps({"ev": "tone", "t": .1, "zero": 100.0 + begun, "from": 400.0, "rise": .6}) + "\n")
    for n in range(1, int(stop - begun)):
        f.write(json.dumps({"ev": "made", "t": n, "frames": round(own(begun + n) * 48000)}) + "\n")
    if env("RESTARTED"): f.write(json.dumps({"ev": "restarted", "t": float(env("RESTARTED")) - begun}) + "\n")
# HyperMe's clock is at 7100 when the meeting begins.
with open(f"{d}/warnings.log", "w") as f:
    f.write("900000\tWARN\thyperme::x\tmeetings: the red sign is not on the screen; red icon: true\n")
    f.write("1010000\tWARN\thyperme::x\tprivate words of something else\n")
    for x in env("SWAPS", "").split():
        at, ms, opened = map(float, x.split(":"))
        f.write(f"{(1000 + opened) * 1000:.0f}\tWARN\thyperme_platform::meeting_capture\tmeeting: the others' recording went silent after a break of {ms:.0f} ms at {(7100 + at) * 1000:.0f}, opening it again at {(7100 + opened) * 1000:.0f}, {(opened - at) * 1000:.0f} ms not heard so far\n")
    # RIPS: <torn since>:<opened>
    for x in env("RIPS", "").split():
        since, opened = map(float, x.split(":"))
        f.write(f"{(1000 + opened) * 1000:.0f}\tWARN\thyperme_platform::meeting_capture\tmeeting: the others' recording is torn since {(7100 + since) * 1000:.0f}, opening it again at {(7100 + opened) * 1000:.0f}\n")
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
  local closed=1060.2 minutes=0.9 v
  for v in ${vars[@]+"${vars[@]}"}; do case "$v" in CLOSED=*) closed=${v#*=} ;; MINUTES=*) minutes=${v#*=} ;; esac; done
  got=$(python3 -I - "$root" "$d" "$closed" "$minutes" 2>&1 << 'PY'
import json, sys
sys.path.insert(0, sys.argv[1] + "/rig/live")
import candidate
d = sys.argv[2]
found = candidate.judge(f"{d}/them.wav", f"{d}/me.wav", 1000.0, float(sys.argv[3]), f"{d}/tone.jsonl", f"{d}/warnings.log", 900.0, -6100.0, float(sys.argv[4]))
print(candidate.told(found)[0], json.dumps({**found, "txt": list(candidate.proof(found))}))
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
says '.small.count == 0 and .missing.seconds == 0 and .other_sound == 0 and .repaired == [] and .lines == []' "  with no break, and no line of before it"
says '(.against_the_clock | fabs) < 0.01 and .me_zeros.count == 0' "  in step with the clock"
reads WHOLE "a tone whose clock is another" FAST=0.001
says '(.against_the_clock | fabs) < 0.05' "  is still in its place"
reads WHOLE "a start of 2 s without sound" HOLES=0-2
says '.heard.from == 2' "  told"
reads "NOT WHOLE" "a start of 4 s without sound" HOLES=0-4
reads "NOT WHOLE" "a start lost in a recording long enough all the same" HOLES=0-55 SECS=115 TONE_ENDS=125 CLOSED=1115.2
reads "NOT MEASURED" "a tone that began after the recording" HOLES=0-2 TONE_BEGINS=2
reads WHOLE "a break of 90 ms passes" HOLES=20-20.09
says '.small.count == 1 and .small.ms > 85 and .small.ms < 95' "  told, with its length"
reads "NOT WHOLE" "a break of 110 ms does not" HOLES=20-20.11
reads WHOLE "two cuts of 20 ms with no zeros pass" "CUTS=20.4:0.0203 30.7:0.0203"
says '.small.count == 2 and .small.ms >= 40 and .small.ms <= 145' "  told"
reads WHOLE "a cut of 25 ms on a whole second" CUTS=20:0.025
says '.small.count == 1 and .small.ms > 20' "  told"
reads "NOT WHOLE" "a cut of 150 ms with no zeros" CUTS=20:0.15
reads "NOT WHOLE" "5 s cut out of both files, by the clock and by the pitch" CUTS=20:5 SECS=55
says '(.call | length) == 1 and (.wrong | length) >= 1' "  each says it"
reads "NOT WHOLE" "5 s cut out of the call, with another end put on" CUTS=20:5
reads "NOT WHOLE" "2 s of the call that come twice" CUTS=20:-2
reads "NOT WHOLE" "a hole that is filled with too little" HOLES=20-20.08 CUTS=20.08:0.05
reads "NOT WHOLE" "files that end 2.9 s before the clock" CLOSED=1062.9
reads "NOT WHOLE" "files that end 1.1 s before the clock" CLOSED=1061.1
reads WHOLE "files that end 0.9 s before the clock" CLOSED=1060.9
reads "NOT MEASURED" "breaks over 1 % in all" "HOLES=10-10.09 15-15.09 20-20.09 25-25.09 30-30.09 35-35.09 40-40.09"
reads REPAIRED "a death that HyperMe repaired" HOLES=20-20.5 SWAPS=20:27:20.4
says '.repaired == [[20.0, 20.5]] and (.lines | length) == 1 and .missing.of_it_repaired == 0.5' "  told, with its line and how much was lost"
reads "NOT MEASURED" "repaired deaths over 1 % in all" "HOLES=20-20.5 30-30.5" "SWAPS=20:27:20.4 30:27:30.4"
says '(.repaired | length) == 2 and .missing.seconds == 1' "  told, with their sum"
reads "NOT WHOLE" "a hole of the same length with no opening again" HOLES=20-20.5
reads "NOT WHOLE" "one repair does not excuse another hole" "HOLES=20-20.5 40-40.5" SWAPS=20:27:20.4
reads "NOT WHOLE" "an opening again elsewhere excuses nothing" HOLES=20-20.5 SWAPS=40:27:40.4
reads "NOT WHOLE" "an opening again where nothing was lost" SWAPS=20:27:20.4
reads "NOT WHOLE" "back after 2.5 s is too late" HOLES=20-22.5 SWAPS=20:27:20.4
# The recording is torn, and HyperMe opens it again for that.
reads REPAIRED "a torn call that HyperMe opened again" RIPPED=20-20.1 HOLES=20.1-20.5 RIPS=20.03:20.1
says '.repaired == [[20.0, 20.5]] and .missing.seconds >= 0.5 and .missing.seconds < 0.61 and .missing.of_it_repaired == .missing.seconds' "  told, and all of it counts as missing"
says '.marks.word == "BETTER" and .marks.torn_swaps == [[20.03, 20.1]] and .marks.harm == [] and (.marks.torn | length) == 1' "  better, by the marks of the proof"
says '.txt | length == 5 and (.[0] | startswith("MARKS OF THE PROOF: BETTER")) and (.[1] | test("longest hole: 0\\.5")) and (.[2] | test("missing in all: (0\\.[89]|1\\.0)")) and (.[3] | startswith("torn stretches: 1: 20.0-20.1 s (0.1 s)")) and (.[4] | startswith("torn swaps: 1: since 20.03 s, opened at 20.10 s; harm: 0"))' "  each told"
reads "NOT WHOLE" "one that came back over 2 s after the opening" RIPPED=20-20.1 HOLES=20.1-22.2 RIPS=20.03:20.1
reads "NOT WHOLE" "one that was torn before it says so" RIPPED=20-20.5 HOLES=20.5-20.9 RIPS=20.4:20.5
reads "NOT WHOLE" "one left torn until it was opened again" RIPPED=20-22 HOLES=22-22.4 RIPS=20.03:22
reads "NOT WHOLE" "one never opened again" RIPPED=20-20.5
reads "NOT WHOLE" "nor with 1.4 ms of zeros in each block" RIPPED=20-20.5 RIP_MS=1.4
says '(.marks.torn | length) == 1 and .marks.torn_swaps == []' "  told as torn"
reads REPAIRED "opened again, such a one passes too" RIPPED=20-20.3 RIP_MS=1.4 HOLES=20.3-20.5 RIPS=20.03:20.3
says '.missing.seconds >= 0.5 and .missing.seconds < 0.61' "  and all of it counts as missing"
reads "NOT WHOLE" "one excuses no hole elsewhere" RIPPED=20-20.1 "HOLES=20.1-20.5 40-40.5" RIPS=20.03:20.1
reads "NOT WHOLE" "one that never came back" RIPPED=59-59.1 HOLES=59.1-60 RIPS=59.03:59.1
reads "NOT MEASURED" "two of them over 1 % in all" "RIPPED=20-20.1 30-30.1" "HOLES=20.1-20.5 30.1-30.5" "RIPS=20.03:20.1 30.03:30.1"
says '(.repaired | length) == 2 and .marks.word == "BETTER"' "  and the word is not the verdict"
reads "NOT WHOLE" "opened again as torn where the sound was good" HOLES=20.1-20.5 RIPS=20.03:20.1
says '.marks.word == "HARM" and (.marks.harm | length) == 1 and (.call | any(startswith("HARM")))' "  is harm, and named so"
reads "NOT WHOLE" "also when that lost nothing" RIPS=20.03:20.1
says '.marks.word == "HARM" and .missing.seconds == 0' "  harm too"
reads "NOT WHOLE" "harm beside a tear that was mended" RIPPED=20-20.1 "HOLES=20.1-20.5" "RIPS=20.03:20.1 40:40.1"
says '.marks.word == "HARM"' "  is the word"
reads REPAIRED "a death with crumbs in it is as it was" RIPPED=20-20.1 HOLES=20.1-20.5 SWAPS=20:27:20.4
says '.marks.word == "NO ANSWER" and .marks.torn == []' "  and is no tear"
reads "NOT WHOLE" "torn for 11 s" RIPPED=20-31
says '.marks.word == "DOES NOT HELP" and .marks.longest_hole > 10.9 and .marks.longest_hole < 11.2' "  does not help"
reads "NOT WHOLE" "torn for 1 s, and 6 s of zeros" RIPPED=20-21 HOLES=40-46
says '.marks.word == "DOES NOT HELP" and .marks.missing_percent > 10' "  10 % does not help either"
reads "NOT WHOLE" "torn for 1 s, and 3 s of zeros" RIPPED=20-21 HOLES=40-43
says '.marks.word == "IN BETWEEN"' "  is in between"
reads "NOT WHOLE" "torn for 0.5 s, and 11 s of zeros in a longer call" RIPPED=20-20.5 HOLES=40-51 SECS=160 TONE_ENDS=170 CLOSED=1160.2
says '.marks.word == "IN BETWEEN" and .marks.missing_percent < 10' "  is in between too"
reads WHOLE "a whole call"
says '.marks.word == "NO ANSWER" and (.txt[0] | startswith("MARKS OF THE PROOF: NO ANSWER"))' "  gives no answer"
reads "NOT MEASURED" "nor does one with no count of the tone" -- ': > tone.jsonl'
says '.marks == null and (.txt[0] | startswith("MARKS OF THE PROOF: NO ANSWER"))' "  and says it"
# The marks at their edges: <word> <longest hole> <percent> <longest torn stretch>
marks() {
  local got
  got=$(python3 -I -c 'import sys; sys.path.insert(0, sys.argv[1]); import candidate; a, b, c = map(float, sys.argv[2:]); print(candidate.marks([a], b, [(20, 20 + c)], [], [], True)["word"])' "$root/rig/live" "$2" "$3" "$4")
  if [ "$got" = "$1" ]; then pass "a hole of $2 s, $3 % and $4 s torn: $1"; else fail "a hole of $2 s, $3 % and $4 s torn: $1 (said $got)"; fi
}
marks BETTER 10 3 1
marks "IN BETWEEN" 10.1 3 1
marks "IN BETWEEN" 10 3.1 1
marks "IN BETWEEN" 10 9.9 10
marks "DOES NOT HELP" 10 2 10.1
marks "DOES NOT HELP" 10 10 1
# What is excused is one tear, of 2 s at most, and no hole with good sound on both sides.
reads "NOT WHOLE" "5.3 s lost but for five crumbs" "HOLES=20-20.06 20.07-21.2 21.21-22.4 22.41-23.6 23.61-24.8 24.81-25.3" RIPS=20.07:24.82
reads "NOT WHOLE" "a hole of 1.9 s between two tears" "RIPPED=20-20.03 24-24.04" "HOLES=21-22.9 24.04-24.5" RIPS=20.02:24.05
says '.call | any(contains("from 21.00 to 22.90 s"))' "  told"
# Harm: no crumb in the 0.5 s before, and none counts that an opening before had dealt with.
harm() { # <name> <how many> [VARIABLE=value…]
  local name=$1 n=$2
  shift 2
  reads "NOT WHOLE" "$name" "$@"
  says ".marks.word == \"HARM\" and (.marks.harm | length) == $n" "  is harm"
}
harm "opened again 3 s after a tear had mended by itself" 1 RIPPED=20-20.1 HOLES=23.2-23.6 RIPS=23:23.2
harm "opened again 0.9 s after it" 1 RIPPED=20-20.1 HOLES=21-21.4 RIPS=20.03:21
harm "a second opening in good sound, 3 s after a late first" 1 RIPPED=20-21 HOLES=21-21.4 "RIPS=20.03:21 23.9:24"
harm "a second opening right after the tone was back" 1 RIPPED=20-20.2 HOLES=20.2-20.6 "RIPS=20.03:20.1 20.6:20.65"
harm "and right after a death's" 1 RIPPED=20-20.1 HOLES=20.1-20.5 SWAPS=20:27:20.2 RIPS=20.5:20.55
# Silence since the tear is no good sound: red, and no harm.
no_harm() { # <name> [VARIABLE=value…]
  reads "NOT WHOLE" "$@"
  says '.marks.word != "HARM" and .marks.harm == [] and (.marks.torn_swaps | length) == 1' "  is no harm"
}
no_harm "opened again 1.2 s after the last crumb, silent since" RIPPED=20-21 HOLES=21-22.6 RIPS=20.95:22.2
no_harm "opened again after a death, in the silence it left" "HOLES=20-20.55 20.56-20.9 20.91-21.3 21.31-21.8 21.81-22.45 22.46-22.9" SWAPS=20:20:20.1 RIPS=20.56:22.5
# The mended one is still judged as any loss is.
reads "NOT WHOLE" "0.15 s cut out where a tear was mended" RIPPED=20-20.1 HOLES=20.1-20.3 CUTS=20.3:0.15 RIPS=20.03:20.1
says '.call | length == 1 and (.[0] | contains("missing from 20.00 to 20.30 s"))' "  and is no mended one"
reads "NOT MEASURED" "a tone that stood still where a tear was mended" RIPPED=20-20.1 HOLES=20.1-20.5 TONE_STILL=20.1-20.5 RIPS=20.03:20.1
says '.why | any(contains("stood still"))' "  for that"
reads REPAIRED "a mended tear off the pieces' edges" RIPPED=20.03-20.13 HOLES=20.13-20.47 RIPS=20.06:20.13
reads "NOT WHOLE" "0.1 s without the tone right after a mended one" RIPPED=20-20.1 HOLES=20.1-20.5 FAINT=20.5-20.6 RIPS=20.03:20.1
# The marks count what is torn whole, also where the tone is strong enough for the reader.
reads "NOT WHOLE" "8 tears of 9 s in 10 minutes, with 3 ms of zeros in each block" "RIPPED=60-69 120-129 180-189 240-249 300-309 360-369 420-429 480-489" RIP_MS=3 SECS=600 TONE_ENDS=610 CLOSED=1600.2
says '.marks.word == "DOES NOT HELP" and (.marks.torn | length) == 8 and .marks.missing_percent > 11.9 and .marks.missing_percent < 12.2 and .marks.longest_hole > 8.9 and .marks.longest_hole < 9.2' "  all of them count"
reads "NOT WHOLE" "5 s cut out with nothing in their place" CUTS=20:5
says '.marks.longest_hole > 4.9 and .marks.longest_hole < 5.1 and .marks.missing_percent > 8' "  are a hole of 5 s for the marks"
# Silence at the ends: a late start is a hole, and a tone that did not last answers nothing.
ten=(SECS=600 CLOSED=1600.2 MINUTES=9.9 RIPPED=30-30.1 RIPS=30.05:30.1)
reads "NOT WHOLE" "a call silent for its first 12 s of 10 minutes" "${ten[@]}" "HOLES=0-12 30.1-30.5" TONE_ENDS=610
says '.marks.word == "IN BETWEEN" and .marks.longest_hole == 12 and .marks.missing_percent > 2 and .marks.missing_percent < 2.1' "  has a hole of 12 s for the marks"
reads "NOT MEASURED" "one silent from 320 to 570 s, with a tone that ended at 300 s" "${ten[@]}" "HOLES=30.1-30.5 320-570" TONE_ENDS=300
says '.marks.word == "NO ANSWER" and (.marks.torn | length) == 1' "  gives no answer"
reads "NOT MEASURED" "a tone that began before the recording and ended 7 s before it" RIPPED=30-30.1 HOLES=30.1-30.5 RIPS=30.05:30.1 TONE_ENDS=53
says '.marks.word == "NO ANSWER"' "  gives none either"
reads REPAIRED "a call silent for its first 2 s" RIPPED=30-30.1 "HOLES=0-2 30.1-30.5" RIPS=30.05:30.1
says '.marks.word == "BETTER" and .marks.longest_hole < 0.6 and .marks.missing_percent < 1' "  began as any does"
reads "NOT WHOLE" "a harm found before the tone ended" SECS=600 CLOSED=1600.2 MINUTES=9.9 RIPS=30.05:30.1 TONE_ENDS=300
says '.marks.word == "HARM"' "  is still harm"
odd() { # <what it lacks> <sed>
  rm -rf "$scratch/case"
  (export RIPS=20.03:20.1; made_up "$scratch/case") && sed -i.b "$2" "$scratch/case/warnings.log"
  if python3 -I -c 'import sys; sys.path.insert(0, sys.argv[1]); import lost; lost.swaps_of(sys.argv[2], 7100, 7160)' "$root/rig/live" "$scratch/case/warnings.log" 2> /dev/null; then fail "$1"; else pass "$1"; fi
}
odd "its line in other words is not read" 's/torn since/torn from/'
odd "nor half of it" 's/, opening it again.*//'
reads "NOT WHOLE" "a loss for good" HOLES=20-60
reads "NOT WHOLE" "a loss for good that was opened again" HOLES=20-60 SWAPS=20:27:20.4
reads "NOT WHOLE" "a loss in the last second" HOLES=59.5-60
reads "NOT WHOLE" "never a sound" HOLES=0-60
reads "NOT WHOLE" "a stretch that is not zeros and has no tone" FAINT=20-21
reads "NOT WHOLE" "another tone in the tone's place for 5 s" OTHER=20-25
reads "NOT WHOLE" "a loud tone in the tone's place for 5 s" OTHER=20-25 LOUD=20-25
reads "NOT WHOLE" "a noise in the tone's place for 5 s" NOISE=20-25
reads "NOT WHOLE" "a noise for 8 s, torn by zeros in every piece" TORN=20-28
reads "NOT WHOLE" "a noise for 0.3 s, torn in the same way" TORN=20-20.3
reads WHOLE "two breaks off the pieces' edges" "HOLES=20.013-20.108 30.047-30.142"
says '.small.ms >= 189 and .small.ms <= 192' "  are no longer than they are"
reads "NOT WHOLE" "another tone in the tone's place for 0.3 s" OTHER=20-20.3
reads "NOT MEASURED" "a hole that the tone's own program made" HOLES=20-20.5 TONE_STILL=20-20.5
reads "NOT WHOLE" "another hole is not the tone's for that" "HOLES=20-20.5 40-40.5" TONE_STILL=20-20.5
reads "NOT MEASURED" "a tone that ended early" TONE_ENDS=40
reads "NOT MEASURED" "an output changed on the way" RESTARTED=30
reads WHOLE "an output changed after the recording" RESTARTED=65
reads "NOT MEASURED" "no count of the tone" -- ': > tone.jsonl'
reads WHOLE "a loud sound of the Mac beside the tone" LOUD=20-24
says '.other_sound > 3.8 and .other_sound < 4.2 and .missing.seconds == 0' "  told, and nothing is missing under it"
reads WHOLE "a loud one does not hide a cut elsewhere" LOUD=20-20.3 CUTS=40.4:0.0203
says '.small.count == 1' "  which is counted"
reads "NOT WHOLE" "nor one under it" LOUD=20-24 CUTS=22:0.5
reads "NOT WHOLE" "the user's side with nothing for a second" ME_HOLES=20-21
reads "NOT MEASURED" "the user's side nearly dead: 90 ms of every 200" ME_EVERY=90
says '.me_zeros.count > 290 and .me_zeros.percent > 44' "  told"
reads WHOLE "the user's side with one break of 90 ms" ME_HOLES=20-20.09
says '.me_zeros.count == 1 and .me_zeros.ms == 90' "  told"
reads WHOLE "the user's side that begins after 1 s" ME_HOLES=0-1
reads "NOT WHOLE" "a user's side that never was" ME_HOLES=0-60
# HyperMe holds back the microphone's last 200 ms, so 0.2 s less is as it should be, 0.15 s either way.
reads WHOLE "the user's file 0.06 s shorter" ME_LESS=0.06
reads WHOLE "the user's file 0.34 s shorter" ME_LESS=0.34
reads "NOT WHOLE" "the user's file 0.04 s shorter" ME_LESS=0.04
reads "NOT WHOLE" "the user's file 0.36 s shorter" ME_LESS=0.36
reads "NOT WHOLE" "the user's file 0.2 s longer" ME_LESS=-0.2
reads "NOT MEASURED" "both files cut at one place" ME_LESS=0 CLOSED=1090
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
    python3 -I "$root/rig/live/candidate.py" "$scratch/meetings" "$3" "$4" "$scratch/case/tone.jsonl" "$scratch/case/warnings.log" 0.9 > "$scratch/said.json" 2> "$scratch/error.txt" || got=$?
    if [ "$got" = "$1" ]; then pass "$2"; else fail "$2 (status $got: $(head -c 400 "$scratch/said.json" "$scratch/error.txt"))"; fi
  }
  rm -rf "$scratch/case" && made_up "$scratch/case"
  mkdir -p "$scratch/meetings/this" "$scratch/meetings/other"
  : > "$scratch/meetings/.DS_Store"
  cp "$scratch/case/them.wav" "$scratch/case/me.wav" "$scratch/meetings/this/"
  # Closed 60.2 s after it was made.
  python3 -I -c 'import os, sys; one = os.stat(sys.argv[1]); [os.utime(f, (one.st_birthtime + 60.2,) * 2) for f in sys.argv[1:]]' \
    "$scratch/meetings/this/me.wav" "$scratch/meetings/this/them.wav"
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
  if jq -e '.proof | length == 5 and (.[0] | startswith("MARKS OF THE PROOF: NO ANSWER"))' "$scratch/said.json" > /dev/null; then pass "  with the marks in words"; else fail "  with the marks in words"; fi
  if [ "$(jq -r .meeting "$scratch/said.json")" = this ]; then pass "  by its name"; else fail "  by its name"; fi
  runs 2 "none that began then" $((now - 600)) $((now - 500))
  runs 2 "two that began then" 0 $((now + 60))
fi

# Nothing here may print this shell's variables: `export` or `env` with no name after it does.
if grep -nE '^[^#]*(\b(export|declare|env|set)( +-[a-zA-Z]+)?[[:space:]]*([;|&)]|$)|printenv|export \$\{)' "$root/scripts/test-candidate-sitting.sh" "$root/rig/live/candidate-tone.sh"; then
  fail "nothing prints the shell's variables"
else pass "nothing prints the shell's variables"; fi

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
