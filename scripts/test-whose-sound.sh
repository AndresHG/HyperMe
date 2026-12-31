#!/bin/bash
# Offline tests of who lost the call's sound in the sitting on a hosted Mac (issue 1630): rig/live/whose.py on made-up
# recordings, and whether rig/live/candidate.py may call a tone missing that is there. No sound, no app, no permission.
#   bash scripts/test-whose-sound.sh
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd -P)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
python3 -I - "$root" "$scratch" << 'PY'
import array, json, math, os, sys, wave
root, d = sys.argv[1:]
sys.path.insert(0, root + "/rig/live")
import candidate, whose
SECS, VOICE, failed = 30, 2000, 0
NAMES = ("hyperme", "played", "tap-a", "tap-b")


def turns(own): return 400 * own + .3 * own * own
# The meeting begins at 1000 s of the wall clock and at 100 of the listener's; the tone 5 s and the listener 2 s before.
def tone_at(rate, begin, end):
    return array.array("h", (round(328 * math.sin(2 * math.pi * (turns(i / rate + 5) % 1))) for i in range(round(begin * rate), round(end * rate))))
BASE = {16000: tone_at(16000, 0, SECS), 48000: tone_at(48000, -2, SECS + 1)}


def recording(name, what):
    """The samples of a recording to which `what` happened, by the meeting's seconds, and the lines of its log."""
    rate, zero = (16000, 0) if name == "hyperme" else (48000, -2)
    x, breaks, odd = array.array("h", BASE[rate]), [], []
    for one in what:
        kind, a, b = one
        i, j = round((a - zero) * rate), round((b - zero) * rate)
        def turn(m, hz): return math.sin(2 * math.pi * hz * (m / rate + zero))
        if kind == "zeros": x[i:j] = array.array("h", bytes(2 * (j - i)))
        elif kind == "riddled":  # 15 ms of zeros in every 25
            for m in range(i, j, rate // 40): x[m:m + rate * 15 // 1000] = array.array("h", bytes(2 * (rate * 15 // 1000)))
        elif kind == "crumbs":  # 6 ms of zeros in every 50, over a tone that is there
            for m in range(i, j, rate // 20): x[m:m + rate * 6 // 1000] = array.array("h", bytes(2 * (rate * 6 // 1000)))
        elif kind == "voice":
            for m in range(i, j): x[m] = round(410 * turn(m, VOICE))
        elif kind == "beside":
            for m in range(i, j): x[m] += round(410 * turn(m, VOICE))
        elif kind == "torn":  # each block of 512 at 48000 from another moment
            size = 512 * rate // 48000
            for n, m in enumerate(range(i, j, size)): x[m:m + size] = x[m - (n * 37 % 97 + 3) * rate // 1000:][:size]
        elif kind == "half":
            for m in range(i, j): x[m] //= 2
        elif kind == "cut": del x[i:j]; x.extend([0] * (j - i)) if name == "hyperme" else breaks.append((i, a, 0.0))
        elif kind == "break": breaks.append((i, a, b - a)); x[i:j] = array.array("h", [9999] * (j - i))
        elif kind == "again":  # the sound from b to a comes a second time, stamped as the first
            x[i:i] = x[j:i]; odd.append({"ev": "back", "side": name, "at": 100 + a, "ms": (b - a) * 1000, "frame": i})
        elif kind in ("empty", "back"): odd.append({"ev": kind, "side": name, "at": 100 + a, "ms": -7, "frame": i})
    lines = []
    for i, a, long in sorted(breaks, reverse=True):
        if long: del x[i:i + round(long * rate)]
    gone = 0
    for i, a, long in sorted(breaks):
        if long: lines.append({"ev": "break", "side": name, "at": 100 + a, "ms": long * 1000, "frame": i - gone, "jump": long * rate})
        gone += round(long * rate)
    if name != "hyperme":
        lines = sorted(lines + odd, key=lambda r: r["at"])
        count = lambda e: sum(r["ev"] == e for r in lines)
        lines.append({"ev": "held", "side": name, "at": 98.0, "frames": len(x), "breaks": count("break"), "back": count("back"),
                      "empty": count("empty"), "untimed": 0, "full": False, "faint": 0})
    return rate, x, lines


def write(path, rate, x):
    with wave.open(path, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate); w.writeframes(x.tobytes())


def made(change=None, swaps=(), rips=(), **what):
    log = []
    for name in NAMES:
        rate, x, lines = recording(name, what.get(name.replace("-", "_"), []))
        write(f"{d}/{name}.wav", rate, x); log += lines
    write(f"{d}/me.wav", 16000, array.array("h", [5, -5]) * (8000 * SECS - 1600))
    open(f"{d}/held.jsonl", "w").write("".join(json.dumps(r) + "\n" for r in log))
    with open(f"{d}/tone.jsonl", "w") as f:
        f.write(json.dumps({"ev": "tone", "t": .1, "zero": 95.0, "from": 400.0, "rise": .6}) + "\n")
        for n in range(1, SECS + 8): f.write(json.dumps({"ev": "made", "t": n, "frames": n * 48000}) + "\n")
    with open(f"{d}/warnings.log", "w") as f:
        f.write("1010000\tWARN\tx\tmicrophone: A buffer underrun or overrun occurred.\n")
        for at, opened in swaps:
            f.write(f"{(1000 + opened) * 1000:.0f}\tWARN\tx\tmeeting: the others' recording went silent after a break of 17 ms at {(7100 + at) * 1000:.0f}, opening it again at {(7100 + opened) * 1000:.0f}, 600 ms not heard so far\n")
        for since, opened in rips:
            f.write(f"{(1000 + opened) * 1000:.0f}\tWARN\tx\tmeeting: the others' recording is torn since {(7100 + since) * 1000:.0f}, opening it again at {(7100 + opened) * 1000:.0f}\n")
    if change: change()
    return whose.compare(f"{d}/hyperme.wav", f"{d}/me.wav", 1000.0, f"{d}/tone.jsonl", f"{d}/warnings.log", 900.0, -6100.0, d, f"{d}/held.jsonl", VOICE)


def ok(name, yes, why=""):
    global failed
    failed += not yes
    print(("ok " if yes else "not ok ") + name + ("" if yes else f" ({str(why)[:900]})"), flush=True)


def by(found): return [s["whose"] for s in found["stretches"]]
def case(name, want, check=lambda f: True, **what):
    found = made(**what)
    list(whose.told(found)); json.dumps(found)
    ok(name, by(found) == want and check(found), [by(found), found["answer"], found["heard"], [(s["says"], s["inside"]["hyperme"]["shape"], s["inside"]["hyperme"]["lost_s"]) for s in found["stretches"]]])
    return found


def says(text): return lambda f: any(text in line for line in f["answer"])
HOLE = [("zeros", 10, 13)]
case("nothing lost says nothing of whose it was", [], says("NOT REPRODUCED"))
found = case("a hole that only HyperMe has is HyperMe's", [whose.OURS], says("0.4 stops"), hyperme=HOLE, swaps=[(12.4, 13)])
s = found["stretches"][0]
ok("  one long run of zeros, told as that", s["inside"]["hyperme"]["shape"] == "one long run of exact zeros" and s["inside"]["hyperme"]["zeros"]["longest_ms"] == 3000, s["inside"]["hyperme"])
ok("  with HyperMe's line and the microphone's warning", len(s["opened_again"]) == 1 and s["microphone_warnings"] == [10.0], s)
ok("  and the control says that the two never differed", says("never differed")(found), found["answer"])
case("a hole of all is the machine's", [whose.MACHINE], says("NOT HYPERME'S"), hyperme=HOLE, played=HOLE, tap_a=HOLE, tap_b=HOLE)
case("one that was played, and all recordings of system sound lost, is macOS's", [whose.MACOS], says("NOT HYPERME'S"), hyperme=HOLE, tap_a=HOLE, tap_b=HOLE)
case("one of the listener's two lost it too: macOS does it to one alone", [whose.ONE], says("THE CONTROL: 1 times"), hyperme=HOLE, tap_a=HOLE)
case("only HyperMe, and elsewhere one of the two alone: both facts", [whose.OURS], lambda f: says("0.4 stops")(f) and says("THE CONTROL: 1 times")(f), hyperme=HOLE, tap_b=[("riddled", 20, 22)])
found = case("a dead recording is no witness, and the other still is", [whose.OURS], hyperme=[("zeros", 20, 22)], tap_a=[("zeros", 5, 31)])
ok("  told as dead, never as whole", "had died at 5.0" in found["stretches"][0]["says"]["tap-a"], found["stretches"][0]["says"])
case("nor when it came back", [whose.OURS], lambda f: "had died" in f["stretches"][0]["says"]["tap-a"], hyperme=[("zeros", 20, 22)], tap_a=[("zeros", 5, 7)])
case("both dead: no witness", [whose.NOBODY], says("NOT ANSWERED"), hyperme=[("zeros", 20, 22)], tap_a=[("zeros", 5, 31)], tap_b=[("zeros", 6, 31)])
case("the stretch in which they die counts", [whose.MACOS], hyperme=HOLE, tap_a=[("zeros", 9.99, 31)], tap_b=[("zeros", 10.1, 31)])
def said(f): return [x for s in f["stretches"] for x in s["only_hyperme"]]
RIDDLED = [("riddled", 10, 13)]
case("a witness that lost over half of it, all along, is mixed: nobody's", [whose.MIXED], lambda f: says("NOT ANSWERED")(f) and not said(f), hyperme=HOLE, tap_a=RIDDLED, tap_b=RIDDLED)
# HyperMe comes back late, or the taps lose only the beginning: what they kept is HyperMe's own loss.
def late(seconds, taps): return lambda f: says("0.4 stops")(f) and not says("NOT HYPERME'S")(f) and len(said(f)) == 1 and abs(said(f)[0]["seconds"] - seconds) < .04 and said(f)[0]["taps"] == taps
found = case("what both kept of a hole that began in all is only HyperMe's", [whose.MIXED], late(4.8, 2), hyperme=[("zeros", 10, 20)], tap_a=[("zeros", 10, 15.2)], tap_b=[("zeros", 10, 15.2)])
ok("  with the seconds that a tap has and HyperMe lacks", all(abs(x - 4.8) < .04 for x in found["stretches"][0]["taps_have_s"].values()), found["stretches"][0]["taps_have_s"])
ok("  and the last line says how many living witnesses it had", "15.20-20.00 s: 2 taps + played" in found["answer"][-1], found["answer"])
case("a hole of `played` that both taps heard for the most part is not the machine's", [whose.MIXED], late(2.55, 2), hyperme=HOLE, played=HOLE, tap_a=[("zeros", 10, 10.45)], tap_b=[("zeros", 10, 10.45)])
case("the same with one of them dead has one witness", [whose.MIXED], late(4.8, 1), hyperme=[("zeros", 10, 20)], tap_a=[("zeros", 4, 31)], tap_b=[("zeros", 10, 15.2)])
case("with HyperMe back 200 ms late in 10 s", [whose.MACOS], late(.2, 2), hyperme=[("zeros", 10, 20)], tap_a=[("zeros", 10, 19.8)], tap_b=[("zeros", 10, 19.8)])
case("when one tap has all of it and the other nothing, it is not said that it is not HyperMe's", [whose.ONE], lambda f: not says("NOT HYPERME'S")(f) and says("NOT ANSWERED")(f), hyperme=HOLE, tap_a=HOLE)
# The files are not in step to the last 100 ms, and a hole beside a hole is the same one.
for ms in (30, 60, 80, 100, 120):
    for sign in (1, -1):
        MOVED = [("zeros", 10 + sign * ms / 1000, 10.12 + sign * ms / 1000)]
        case(f"the same hole of 120 ms, {sign * ms} ms away, is macOS's", [whose.MACOS], lambda f: says("NOT HYPERME'S")(f) and says("never differed")(f), hyperme=[("zeros", 10, 10.12)], tap_a=MOVED, tap_b=MOVED)
        case("  and in all the machine's, which stays a witness", [whose.MACHINE, whose.MACHINE], hyperme=[("zeros", 10, 10.12), ("zeros", 20, 21)], played=MOVED + [("zeros", 20, 21)], tap_a=MOVED + [("zeros", 20, 21)], tap_b=MOVED + [("zeros", 20, 21)])
case("one of 120 ms that only HyperMe has is still found", [whose.OURS], late(.12, 2), hyperme=[("zeros", 10, 10.12)])
case("also with a hole of the others 300 ms away", [whose.OURS], late(.12, 2), hyperme=[("zeros", 10, 10.12)], tap_a=[("zeros", 10.42, 10.54)], tap_b=[("zeros", 10.42, 10.54)])
found = case("with `played` dead, what a recording heard was played", [whose.OURS], hyperme=HOLE, played=[("zeros", 9, 31)])
ok("  and it is no witness", "HyperMe heard" in found["stretches"][0]["says"]["played"], found["stretches"][0]["says"])
case("a break of 17 ms in all does not hide who lost the rest", [whose.OURS], lambda f: [b["what"] for b in f["stretches"][0]["inside"]["tap-a"]["blocks"]] == ["break"],
     hyperme=HOLE, played=[("break", 10, 10.017)], tap_a=[("break", 10, 10.017)], tap_b=[("break", 10, 10.017)])
case("a break of 1 s in which no blocks came is a hole, and no death", [whose.MACOS, whose.OURS], lambda f: f["heard"]["tap-a"]["died_at"] is None,
     hyperme=[("zeros", 10, 11), ("zeros", 20, 22)], tap_a=[("break", 10, 11)], tap_b=[("break", 10, 11)])
case("after breaks its moments are still right", [whose.MACOS], hyperme=[("zeros", 20, 20.2)], tap_a=[("break", 5, 5.3), ("zeros", 20, 20.2)], tap_b=[("break", 8, 8.4), ("zeros", 20, 20.2)])
found = case("blocks with no samples and those back in time are told, with their moment", [whose.OURS], hyperme=HOLE, tap_a=[("empty", 10.5, 0), ("back", 11, 0)])
ok("  in the stretch and in all", [b["what"] for b in found["stretches"][0]["inside"]["tap-a"]["blocks"]] == ["empty", "back"] and found["heard"]["tap-a"]["blocks_back_in_time"] == 1, found["heard"])

case("after 2 s that came twice its moments are still right", [whose.MACOS], hyperme=[("zeros", 20, 21)], tap_a=[("zeros", 20, 21), ("again", 10, 8)], tap_b=[("zeros", 20, 21), ("again", 12, 10)])
# One hole of the others is one of HyperMe's, not two.
for ms in (60, 100, 180):
    TWO = [("zeros", 10, 10.12), ("zeros", 10.12 + ms / 1000, 10.24 + ms / 1000)]
    for own, shared in ((0, 1), (1, 0)):
        case(f"of two holes {ms} ms apart, {'the first' if own == 0 else 'the second'} is only HyperMe's", [whose.OURS, whose.MACOS][::1 if own == 0 else -1], late(.12, 2), hyperme=TWO, tap_a=[TWO[shared]], tap_b=[TWO[shared]])
    case("  and two that all share stay macOS's", [whose.MACOS] * 2, says("NOT HYPERME'S"), hyperme=TWO, tap_a=TWO, tap_b=TWO)
BETWEEN = [("zeros", 10.15, 10.27)]
case("one that lies between two, 180 ms apart, is not both", [whose.OURS, whose.MACOS], late(.12, 2), hyperme=[("zeros", 10, 10.12), ("zeros", 10.3, 10.42)], tap_a=BETWEEN, tap_b=BETWEEN)

# What is inside, told apart.
def inside(name, what, yes, want=(whose.OURS,)):
    found = made(hyperme=[what])
    one = found["stretches"][0]["inside"]["hyperme"] if found["stretches"] else None
    ok(name, by(found) == list(want) and one is not None and yes(one), [by(found), one and {k: v for k, v in one.items() if k != "runs"}])
inside("many short silences are not one long", ("riddled", 10, 13), lambda x: x["zeros"]["count"] >= 118 and x["zeros"]["longest_ms"] < 16 and "runs of exact zeros" in x["shape"])
inside("the voice in the tone's place is named", ("voice", 10, 13), lambda x: x["shape"] == "another sound" and list(x["other"]) == ["2000 Hz"])
inside("a tone from other moments is not the voice, and no silence", ("torn", 10, 13), lambda x: x["zeros"]["count"] == 0 and "2000 Hz" not in x["other"] and not x["shape"].startswith("one"))
# The file ends 0.6 s early for it: a second stretch.
inside("a cut is told, with its length", ("cut", 10, 10.6), lambda x: x["cut_out_ms"] and abs(x["cut_out_ms"] - 600) < 5, (whose.OURS,) * 2)

found = case("one that was opened again because it was torn is told as that", [whose.OURS], hyperme=HOLE, rips=[(11.9, 12.4)])
ok("  with since when and where", found["stretches"][0]["opened_again"] == [{"torn_since": 11.9, "opened_at": 12.4}], found["stretches"][0]["opened_again"])
found = case("one that died is told as that, and each opening in its own stretch", [whose.OURS] * 2, hyperme=[("zeros", 5, 6), ("zeros", 10, 13)], swaps=[(5.0, 5.8)], rips=[(11.9, 12.4)])
ok("  with its words", [s["opened_again"] for s in found["stretches"]] == [[{"break_ms": 17, "break_at": 5.0, "opened_at": 5.8}], [{"torn_since": 11.9, "opened_at": 12.4}]], [s["opened_again"] for s in found["stretches"]])
ok("  in its lines too", any('"torn_since": 11.9' in line for line in whose.told(found)))

# Whether the reader that gives the red may call a tone missing that is there.
inside("a tone at half its level is called missing by that reader, and this one says what it is", ("half", 10, 13), lambda x: x["shape"].startswith("torn: the tone at another level"))
found = made(hyperme=[("crumbs", 10, 13)])
long = sum(s["to"] - s["from"] for s in found["stretches"])
ok("a tone with 6 ms of zeros in every 50: the time that reader counts is more than what is lost, and this one says how much is there",
   long > 2 and all(s["inside"]["hyperme"]["tone_there_percent"] > 70 for s in found["stretches"]), [(s["from"], s["to"], s["inside"]["hyperme"]["tone_there_percent"]) for s in found["stretches"]])
ok("the voice beside a whole tone is no loss", made(hyperme=[("beside", 10, 13)])["stretches"] == [])

# What cannot be read is not measured, never whole.
def without(name): return lambda: os.remove(f"{d}/{name}")
case("a recording that is not there is no witness", [whose.OURS], lambda f: f["stretches"][0]["says"]["tap-b"].startswith("not read"), hyperme=HOLE, change=without("tap-b.wav"))
def short():
    said = open(f"{d}/held.jsonl").read().splitlines()
    open(f"{d}/held.jsonl", "w").write("\n".join(x for x in said if '"ev": "break"' not in x) + "\n")
case("nor is one that did not tell all its breaks", [whose.NOBODY], lambda f: all(f["stretches"][0]["says"][t].startswith("not read") for t in ("tap-a", "tap-b")),
     hyperme=HOLE, tap_a=[("break", 5, 5.1)], tap_b=[("break", 5, 5.1)], change=short)
print(f"# {failed} failed")
sys.exit(failed > 0)
PY
