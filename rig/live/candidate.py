"""Whether the 20 minutes that the release candidate recorded in the sitting are whole, by its own two files, its
own log and the tone's count (issue 1630; spec 1293, R-9, R-30, AC-36). No other program recorded beside it.

    python3 -I rig/live/candidate.py MEETINGS FROM TO TONE.jsonl WARNINGS.log HZ MINUTES

MEETINGS is the folder with one folder for each meeting. The one that is read began between FROM and TO, by the wall
clock in seconds: of the others only the moment their file was made is asked, and with none or two that fit nothing
is opened. TONE.jsonl is what `SoundCheck tone` writes (rig/probe/listen/SoundCheck.swift): the frames it made each
second. That is what was handed to macOS, not what was heard. Of WARNINGS.log only the lines about meetings, of those
minutes, are kept. It has to run before the Mac sleeps again, and after the meeting has closed: two of the clocks are
read now. Nothing is written or copied, and only numbers and those lines leave the files.

Prints one JSON object. `verdict`, and the exit status:
  WHOLE         0  nothing over MOST_MS is missing of the call's sound
  REPAIRED      0  the same but for deaths of the recording: exact zeros, back within 2 s, each with the line of
                   HyperMe's log that says it opened it again. `repaired` has them. It is told, never called whole
  NOT WHOLE     1  `call`, what is missing of the call's sound, or `wrong`, any other fault
  NOT MEASURED  3  `why`. Never a pass
Exit status 2 when something cannot be read, or the meeting is not found.

A break of up to MOST_MS passes, as in lost.py, but here nobody vouches that it was the Mac's own. `small` has how
many there were and the most they can add up to: a cut that shows no zeros counts as SLACK_S, all that HyperMe
leaves unfilled. Over 1 % of the time is not measured. So is a hole of which the tone's own program missed half.
"""
import array
import json
import os
import sys
import time
import wave

# With -I the script's own folder is not on the path.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lost  # noqa: E402

RATE = 16000
MOST_S = lost.MOST_MS / 1000
# Louder than the tone, which has 328, is another sound; without this one loud sound would hide the tone's cuts.
CLIP = 1000
# How different the two files' lengths may be: each sample is within 50 ms of its place.
APART_S = 0.1
# The app's line when neither macOS nor it saw the sign in that second.
NO_SIGN = "the red sign is not on the screen"


class NotMeasured(Exception):
    pass


def find(meetings, begin, end):
    """The folder of the one meeting that began then, and when it did."""
    fit = []
    for one in os.scandir(meetings):
        try:
            made = os.stat(os.path.join(one.path, "me.wav")).st_birthtime
        except (FileNotFoundError, NotADirectoryError):
            continue
        if begin <= made <= end:
            fit.append((one.path, made))
    if len(fit) != 1:
        raise ValueError(f"{len(fit)} meetings began then, not one")
    return fit[0]


class Tone:
    """What the tone's program says it made, by the seconds of the recording."""

    def __init__(self, path, shift):
        with open(path, encoding="utf-8") as f:
            said = [json.loads(line) for line in f if line.endswith("}\n")]
        zero = [r["zero"] for r in said if r["ev"] == "tone"]
        self.made = [(r["t"] + zero[0] + shift, r["frames"]) for r in said if r["ev"] == "made"] if zero else []
        if len(self.made) < 2:
            raise NotMeasured("the tone's program did not say what it made")

    def missed(self, a, b):
        """The seconds of sound that it did not make around then."""
        before = [m for m in self.made if m[0] <= a - 0.5][-1:] or self.made[:1]
        after = [m for m in self.made if m[0] >= b + 0.5][:1] or self.made[-1:]
        (t, n), (u, m) = before[0], after[0]
        return max(u - t - (m - n) / 48000, 0.0)


def lines_of(path, begin, end):
    """HyperMe's own lines about meetings between two moments of the wall clock."""
    if not os.path.exists(path):
        raise NotMeasured("HyperMe's log is not there, so nothing says that the sign stayed")
    if os.path.exists(path + ".1") and os.stat(path + ".1").st_mtime >= begin:
        raise NotMeasured("HyperMe's log was begun anew in those minutes")
    found = []
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            at, _, rest = line.partition("\t")
            said = rest.rstrip("\n").split("\t")[-1]
            if at.isdigit() and begin <= int(at) / 1000 <= end and said.startswith(("meeting: ", "meetings: ")):
                found.append((round(int(at) / 1000 - begin, 1), said))
    return found


def judge(them, me, started, tone_log, app_log, clock, app_clock, hz, minutes):
    """`clock`, `app_clock`: the wall clock less those of the tone's program and of HyperMe's log."""
    found = {"call": [], "wrong": [], "why": [], "repaired": [], "small": {}, "lines": []}
    call, wrong, why = found["call"], found["wrong"], found["why"]
    rate, samples = lost.sound(them)
    my_rate, my_samples = lost.sound(me)
    if rate != RATE or my_rate != RATE:
        raise ValueError("not a file of HyperMe's, at 16000 a second")
    end, my_end = len(samples) / rate, len(my_samples) / rate
    found["seconds"] = {"call": round(end, 2), "me": round(my_end, 2)}

    # The user's side, and the two together.
    if abs(end - my_end) > APART_S:
        wrong.append(f"one file is {abs(end - my_end):.2f} s longer than the other")
    for a, b in lost.stretches(my_rate, my_samples, lost.SILENT_S):
        if a > 0 or b > lost.START_S:
            wrong.append(f"the user's side has nothing {lost.said(a, b)} (a dictation leaves that too)")

    # HyperMe's log.
    swaps = []
    try:
        found["lines"] = lines_of(app_log, started, started + end)
        swaps, _ = lost.swaps_of(app_log, started - app_clock, started - app_clock + end)
    except NotMeasured as e:
        why.append(str(e))
    for at, said in found["lines"]:
        if NO_SIGN in said:
            wrong.append(f"at {at:.0f} s HyperMe did not see its sign on the screen")

    # The call's side, for as long as the tone played.
    try:
        tone = Tone(tone_log, clock - started)
    except NotMeasured as e:
        why.append(str(e))
        return found
    out = lost.holes(rate, samples)
    first = out[0][1] if out and out[0][0] == 0 else 0.0
    last = min(end, tone.made[-1][0])
    found["heard"] = {"from": round(first, 2), "to": round(last, 2), "tone_missed": round(tone.missed(first, last), 3)}
    if first >= last:
        call.append("the tone was never heard: is the Mac's sound allowed?")
        return found
    if last - first < minutes * 60:
        why.append(f"only {(last - first) / 60:.1f} minutes with the tone, not {minutes:g}")
    big = [(a, b) for a, b in out if a > 0 and a < last and b - a > MOST_S]
    small = [(a, b) for a, b in out if a > 0 and b <= last and b - a <= MOST_S]
    for a, b in big:
        swap = lost.beside(swaps, a, b)
        if tone.missed(a, b) >= (b - a) / 2:
            why.append(f"the tone's own program stood still {lost.said(a, b)}")
        elif b >= last:
            call.append(f"the call's sound never came back after {a:.2f} s")
        elif swap and b - a <= lost.BACK_S:
            found["repaired"].append((round(a, 3), round(b, 3)))
        elif swap:
            call.append(f"the call's sound was away {lost.said(a, b)}, over {lost.BACK_S} s, though HyperMe opened its recording again")
        else:
            call.append(f"the call's sound is missing {lost.said(a, b)}, and HyperMe did not open its recording again")
    for ms, at, _ in swaps:
        if first < at < last:
            call.append(f"HyperMe opened its recording again at {at:.2f} s, where its file lost nothing")

    # Cuts with no zeros, and other sounds, in which such a cut cannot be seen.
    def away(a, b):
        return all(b <= x - lost.PIECE_S or a >= y + lost.PIECE_S for x, y in out)

    clipped = array.array("h", (max(-CLIP, min(CLIP, s)) for s in samples))
    seen = [c for c in lost.cuts(rate, clipped, hz, first, last) if away(c[0], c[1])]
    bare = sum(1 for c in seen if c[3])
    other = sum(b - a for a, b, _, alone in seen if not alone)
    silent = 0.0
    for at, piece in lost.pieces(rate, samples, out, first, last):
        db, strange = lost.level(piece, rate, hz)
        if db >= lost.FLOOR_DB:
            continue
        if strange:
            other += lost.PIECE_S
        else:
            silent = silent or at
    if silent:
        call.append(f"the tone is not there at {silent:.2f} s")
    most = sum(b - a for a, b in small) + bare * lost.SLACK_S
    share = most / (last - first)
    found["small"] = {"count": len(small) + bare, "at_most_ms": round(most * 1000, 1), "percent": round(share * 100, 3)}
    found["other_sound"] = round(other, 1)
    if share > lost.MOST_SHARE:
        why.append("breaks of up to 100 ms take over 1 % of the time")
    if other > lost.MOST_SHARE * (last - first):
        why.append(f"the Mac played another sound for {other:.0f} s")
    return found


def told(found):
    """The verdict and the exit status."""
    if found["call"] or found["wrong"]:
        return "NOT WHOLE", 1
    if found["why"]:
        return "NOT MEASURED", 3
    return ("REPAIRED" if found["repaired"] else "WHOLE"), 0


def main(meetings, begin, end, tone_log, app_log, hz, minutes):
    folder, started = find(meetings, float(begin), float(end))
    clocks = [time.time() - time.clock_gettime(c) for c in (time.CLOCK_UPTIME_RAW, time.CLOCK_MONOTONIC_RAW)]
    files = [os.path.join(folder, name) for name in ("them.wav", "me.wav")]
    found = judge(*files, started, tone_log, app_log, *clocks, int(hz), float(minutes))
    verdict, code = told(found)
    print(json.dumps({"verdict": verdict, "meeting": os.path.basename(folder), **found}))
    return code


if __name__ == "__main__":
    try:
        sys.exit(main(*sys.argv[1:]))
    except (OSError, EOFError, ValueError, KeyError, TypeError, wave.Error) as e:
        print(f"candidate: {e}", file=sys.stderr)
        sys.exit(2)
