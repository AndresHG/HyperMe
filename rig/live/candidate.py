"""Whether the 20 minutes that the release candidate recorded in the sitting are whole, by its own two files, its
own log and the tone's count (issue 1630; spec 1293, R-9, R-30, AC-36). No other program recorded beside it.

    python3 -I rig/live/candidate.py MEETINGS FROM TO TONE.jsonl WARNINGS.log MINUTES

MEETINGS is the folder with one folder for each meeting. The one that is read began between FROM and TO, by the wall
clock in seconds: of the others only the moment their file was made is asked, and with none or two that fit nothing
is opened. TONE.jsonl is what rig/live/Tone.swift writes: its pitch, which rises, and the frames it made each second.
That is what was handed to macOS, not what was heard. Of WARNINGS.log only the lines about meetings, of those
minutes, are kept. It has to run before the Mac sleeps again, and after the meeting has closed: two of the clocks are
read now. Nothing is written or copied, and only numbers and those lines leave the files.

Prints one JSON object. `verdict`, and the exit status:
  WHOLE         0  nothing over MOST_MS at a time is missing of the call's sound
  REPAIRED      0  the same but for deaths of the recording: exact zeros, back within 2 s, each with the line of
                   HyperMe's log that says it opened it again. It is told, never called whole
  NOT WHOLE     1  `call`, what is missing of the call's sound, or `wrong`, any other fault
  NOT MEASURED  3  `why`. Never a pass
Exit status 2 when something cannot be read, or the meeting is not found.

Missing is where the tone is not, whatever else is: zeros, another sound in its place, and time cut out, which the
pitch tells. `missing` is the sum of all of it, repaired or small too, and over 1 % of the time is not measured.
"""
import array
import cmath
import json
import math
import os
import statistics
import sys
import time
import wave

# With -I the script's own folder is not on the path.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lost  # noqa: E402

RATE = 16000
SIZE = round(lost.PIECE_S * RATE)
MOST_S = lost.MOST_MS / 1000
TAU = 2 * math.pi
# HyperMe holds back the microphone's last 200 ms (LEAD in meeting_capture/dictating.rs), and Stop drops them, so the
# user's file is that much shorter. Each file may be 50 ms off its place, and their clocks go apart by some more.
LEAD_S, APART_S = 0.2, 0.15
# From the last sound to the file closed: Stop closes the files without waiting for macOS to let go of the streams.
CLOSING_S = 1
# How far the call's file may move against the clock on the way: 50 ms on each side of its place.
MOVED_S = 0.1
# The least time cut out that counts, as in the app's rule for a break; and how well two readings of the pitch agree.
STEP_S, AGREE_S = lost.BREAK_MS / 1000, 0.003
# So many pieces give one reading of the pitch.
READING = 8
# The tone is there with this much of its usual strength, when what is beside it in pitch is under half of that.
THERE, NOISE = 0.7, 0.35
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
        head = [r for r in said if r["ev"] == "tone"]
        self.made = [(r["t"] + head[0]["zero"] + shift, r["frames"] / 48000) for r in said if r["ev"] == "made"] if head else []
        if len(self.made) < 2:
            raise NotMeasured("the tone's program did not say what it made")
        self.hz, self.rise = head[0]["from"], head[0]["rise"]
        self.changed = [r["t"] + head[0]["zero"] + shift for r in said if r["ev"] == "restarted"]
        # The tone's own second at a second of the file is that less this, while it never stands still.
        self.late = statistics.median(at - own for at, own in self.made)
        # How much faster than the clock it plays: two clocks are never the same.
        (t, own), (u, more) = self.made[0], self.made[-1]
        self.fast = (more - own) / (u - t) - 1

    def pitch(self, at):
        return self.hz + self.rise * (at - self.late)

    def turns(self, at):
        own = at - self.late
        return self.hz * own + self.rise / 2 * own * own

    def around(self, a, b):
        return ([m for m in self.made if m[0] <= a][-1:] or self.made[:1])[0], ([m for m in self.made if m[0] >= b][:1] or self.made[-1:])[0]

    def missed(self, a, b):
        """The seconds of sound that it did not make around then."""
        (t, own), (u, more) = self.around(a - 0.5, b + 0.5)
        return max(u - t - (more - own), 0.0)

    def own(self, at):
        """Its own second at that second of the file, by what it says it made."""
        (t, own), (u, more) = self.around(at, at)
        return own + (at - t) * ((more - own) / (u - t) if u > t else 1)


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


def wave_in(piece, hz):
    """The tone in a piece: its strength and its turn at the middle, as one number; and the power of the rest."""
    w, n = TAU * hz / RATE, len(piece)
    k, a, b, power = 2 * math.cos(w), 0.0, 0.0, 0
    for s in piece:
        a, b = s + k * a - b, a
        power += s * s
    x = (a - b * cmath.exp(-1j * w)) * cmath.exp(-1j * w * (n - 1))
    # The tone's mirror image, taken out: at 400 Hz it would move the turn.
    q = (1 - cmath.exp(-2j * w * n)) / (1 - cmath.exp(-2j * w))
    z = 2 * (n * x - q * x.conjugate()) / (n * n - abs(q) ** 2)
    return z * cmath.exp(1j * w * n / 2), power / n - abs(z) ** 2 / 2


def beside_others(samples, tone, a, b, usual):
    """Whether the tone is there from `a` to `b` under another sound: True, False, or None when that hides it."""
    i, j = max(round(a * RATE), 0), min(round(b * RATE), len(samples))
    n, hz = j - i, tone.pitch((a + b) / 2)
    piece = [s * (1 - math.cos(TAU * (m + 0.5) / n)) for m, s in enumerate(samples[i:j])]

    def strength(at):
        turn, now, total = cmath.exp(-1j * TAU * at / RATE), 1, 0
        for s in piece:
            total += s * now
            now *= turn
        return 2 * abs(total) / n

    if max(strength(hz + d * RATE / n) for d in (-6, -4, 4, 6)) > NOISE * usual:
        return None
    return THERE * usual <= strength(hz) <= usual / THERE


def judged(samples, tone, first, last, out, found):
    """Where the tone is not, besides the zeros in `out`; where another sound hides it; and the readings of its pitch."""
    begin = math.ceil(first / lost.PIECE_S)
    heard = []
    zeros = iter(out)
    hole = next(zeros, None)
    for i in range(begin, int(last / lost.PIECE_S + 1e-6)):
        a, b = i * lost.PIECE_S, (i + 1) * lost.PIECE_S
        while hole and hole[1] <= a:
            hole = next(zeros, None)
        if hole and hole[0] < b:
            heard.append(None)
            continue
        z, rest = wave_in(samples[i * SIZE:(i + 1) * SIZE], tone.pitch((a + b) / 2))
        heard.append((z, rest))
    strengths = [abs(h[0]) for h in heard if h]
    usual = statistics.median(strengths) if strengths else 0
    if usual < 32768 * 10 ** (lost.FLOOR_DB / 20):
        return None
    strange = 32768**2 * 10 ** (lost.FLOOR_DB / 10) / 2

    def good(h):
        return h and THERE * usual <= abs(h[0]) <= usual / THERE and h[1] < strange

    away, hidden = [], []
    # What a hole leaves of a piece is judged by the piece's length of sound on that side of it. Between two holes there
    # is always as much (CRUMB_S), and what does not show the tone is missing.
    for a, b in out:
        for edge, side in ((a, -1), (b, 1)):
            i = round(edge * RATE)
            begins = i - SIZE if side < 0 else i
            piece = samples[max(begins, round(first * RATE)):min(begins + SIZE, round(last * RATE))]
            rest = i % SIZE if side < 0 else -i % SIZE
            if rest and len(piece) >= lost.CUT_S * RATE and not good(wave_in(piece, tone.pitch(edge))):
                away.append((edge - rest / RATE, edge) if side < 0 else (edge, edge + rest / RATE))
    i = 0
    while i < len(heard):
        if heard[i] is None or good(heard[i]):
            i += 1
            continue
        j = i
        while j < len(heard) and heard[j] and not good(heard[j]):
            j += 1
        a, b = (begin + i) * lost.PIECE_S, (begin + j) * lost.PIECE_S
        if any(h[1] >= strange for h in heard[i:j]):
            found["other_sound"] += b - a
        if j - i <= 2 or all(h[1] < strange for h in heard[i:j]):
            # Too short to look closer, or nothing else is there.
            away.append((a, b))
        else:
            at, step = a, 0.125
            while at < b - 1e-6:
                to = min(at + step, b)
                there, middle = None, (at + to) / 2
                for wide in (0.25, 1.0):
                    if there is None and (wide == 0.25 or b - a >= wide):
                        c = max(a, min(middle - wide / 2, b - wide)) if b - a >= wide else middle - wide / 2
                        there = beside_others(samples, tone, c, c + wide, usual)
                if there is not True:
                    (hidden if there is None else away).append((at, to))
                at = to
        i = j

    readings = []
    for i in range(0, len(heard) - READING + 1, READING):
        some = heard[i:i + READING]
        if not all(good(h) for h in some):
            continue
        turns, before = [], 0.0
        for m, (z, _) in enumerate(some):
            at = (begin + i + m + 0.5) * lost.PIECE_S
            turn = cmath.phase(z * cmath.exp(-1j * TAU * (tone.turns(at) % 1)))
            before += math.remainder(turn - before, TAU)
            turns.append(before)
        middle = (READING - 1) / 2
        slope = sum((m - middle) * t for m, t in enumerate(turns)) / sum((m - middle) ** 2 for m in range(READING)) / lost.PIECE_S
        readings.append(((begin + i + READING / 2) * lost.PIECE_S, slope / (TAU * tone.rise)))
    # One that no neighbour agrees with has a cut in it.
    sure = [r for n, r in enumerate(readings)
            if any(0 <= m < len(readings) and abs(readings[m][1] - r[1]) <= AGREE_S for m in (n - 1, n + 1))]
    return away, hidden, sure


def joined(some):
    """Stretches in order, those with less than CRUMB_S between them as one."""
    found = []
    for a, b in sorted(some):
        if found and a - found[-1][1] < lost.CRUMB_S - 1e-6:
            found[-1][1] = max(b, found[-1][1])
        else:
            found.append([a, b])
    return found


def user_side(samples, found):
    out = [(a, b) for a, b in lost.holes(RATE, samples) if a > 0 or b > lost.START_S]
    total, end = sum(b - a for a, b in out), len(samples) / RATE
    found["me_zeros"] = {"count": len(out), "ms": round(total * 1000, 1), "percent": round(total / end * 100, 3)}
    long = [(a, b) for a, b in out if b - a > MOST_S]
    if long:
        found["wrong"].append(f"the user's side has nothing {lost.said(*long[0])}, {len(long)} times in all (a dictation leaves that too)")
    if total > lost.MOST_SHARE * end:
        found["why"].append("the user's side is exact zeros for over 1 % of the time")


def judge(them, me, started, closed, tone_log, app_log, clock, app_clock, minutes):
    """`started`, `closed`: when the files were made and last written, by the wall clock; `clock`, `app_clock`: the wall
    clock less those of the tone's program and of HyperMe's log."""
    found = {"call": [], "wrong": [], "why": [], "repaired": [], "small": {}, "missing": {}, "other_sound": 0.0, "lines": []}
    call, wrong, why = found["call"], found["wrong"], found["why"]
    rate, samples = lost.sound(them)
    my_rate, my_samples = lost.sound(me)
    if rate != RATE or my_rate != RATE:
        raise ValueError("not a file of HyperMe's, at 16000 a second")
    end, my_end = len(samples) / RATE, len(my_samples) / RATE
    found["seconds"] = {"call": round(end, 2), "me": round(my_end, 2), "clock": round(closed - started, 2)}

    if len(samples) == len(my_samples):
        # Only a cut makes them equal to the sample.
        why.append("both files were cut at one place: the meeting ended by itself, not by Stop")
    else:
        if abs(end - my_end - LEAD_S) > APART_S:
            wrong.append(f"the user's file is {end - my_end:.2f} s shorter than the call's, not {LEAD_S}")
        if not -lost.SAME_S <= closed - started - end <= CLOSING_S:
            wrong.append(f"the call's file has {end:.1f} s, and {closed - started:.1f} went by")
    user_side(my_samples, found)

    # HyperMe's log.
    swaps = []
    try:
        found["lines"] = lines_of(app_log, started, closed)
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
    out = lost.holes(RATE, samples)
    first = out[0][1] if out and out[0][0] == 0 else 0.0
    last = min(end, tone.made[-1][0])
    found["heard"] = {"from": round(first, 2), "to": round(last, 2)}
    if any(at < end for at in tone.changed):
        why.append("the Mac's output changed, and the tone ended there")
    if tone.made[0][0] > 0:
        why.append("the tone began after the recording")
    elif first > lost.START_S:
        call.append(f"the call's sound begins only after {first:.1f} s")
    if first >= last:
        return found
    if last - first < minutes * 60:
        why.append(f"only {(last - first) / 60:.1f} minutes with the tone, not {minutes:g}")
    out = [(a, min(b, last)) for a, b in out if a > 0 and a < last]
    silent = lost.stretches(RATE, samples, lost.ZEROS_S)
    seen = judged(samples, tone, first, last, out, found)
    found["other_sound"] = round(found["other_sound"], 1)
    if seen is None:
        call.append("the tone is not there")
        return found
    away, hidden, sure = seen

    # What was opened again as torn, and what that excuses: all of it counts as missing, crumbs and all.
    mended, harm = [], []
    torn_swaps = lost.torn_swaps(silent, swaps)
    for _, opened, a, b, bad in torn_swaps:
        if not bad and b >= last - 1e-6:
            bad = f"the call's sound never came back after {a:.2f} s"
        if bad:
            call.append(bad)
            if bad.startswith("HARM"):
                harm.append(round(opened, 2))
        else:
            mended.append((a, b))

    # Each loss: from, to, and what was cut out there besides, by the pitch before and after it.
    losses = [[a, b, 0.0] for a, b in joined(out + away + mended)]
    for (t, was), (u, now) in zip(sure, sure[1:]):
        cut = now - was
        if cut > STEP_S:
            inside = [x for x in losses if x[0] < u and x[1] > t]
            if inside:
                max(inside, key=lambda x: x[1] - x[0])[2] += cut
            else:
                losses.append([t, t, cut])
    losses.sort()
    repaired, deaths = 0.0, found["repaired"]
    for a, b, cut in losses:
        size = b - a + cut
        # The pieces that the tone is judged in are no finer than this.
        if cut <= MOST_S and any(a >= x - lost.PIECE_S and b <= y + lost.PIECE_S for x, y in mended) and tone.missed(a, b) < (b - a) / 2:
            repaired += size
            continue
        swap = lost.beside(swaps, a, b) if size > MOST_S and b > a else None
        if size <= MOST_S:
            continue
        if b > a and tone.missed(a, b) >= (b - a) / 2:
            why.append(f"the tone's own program stood still {lost.said(a, b)}")
        elif b > a and b >= last - 1e-6:
            call.append(f"the call's sound never came back after {a:.2f} s")
        elif swap and b - a <= lost.BACK_S and cut <= MOST_S:
            deaths.append((round(a, 3), round(b, 3)))
            repaired += size
        elif swap:
            call.append(f"{size:.2f} s of the call are missing at {a:.2f} s, over {lost.BACK_S} s or cut out, though HyperMe opened its recording again")
        elif cut > b - a:
            call.append(f"{cut:.2f} s were cut out of the call after {a:.2f} s")
        else:
            call.append(f"the call's sound is missing {lost.said(a, b)}, and HyperMe did not open its recording again")
    for ms, at, _ in swaps:
        if first < at < last:
            call.append(f"HyperMe opened its recording again at {at:.2f} s, where its file lost nothing")

    # The crumbs of a recording that died are no tear.
    torn = lost.left_torn(silent, deaths, last)
    for a, b in lost.left_torn(silent, deaths + mended, last):
        call.append(f"the call's sound is torn {lost.said(a, b)}, and HyperMe left it so")
    found["repaired"] = sorted(deaths + [(round(a, 3), round(b, 3)) for a, b in mended])

    # The call's file against the clock.
    if sure:
        # Where the file keeps the clock's time and not the tone's, a tone that is faster is higher too, and that is no
        # shift. Which of the two it is does not show, so the reading that agrees best with itself counts.
        def against(fast):
            some = [(at, at - tone.late + e - tone.own(at) - fast * tone.pitch(at) / tone.rise)
                    for at, e in sure if tone.missed(at - 1, at + 1) < 0.05]
            middle = statistics.median(s for _, s in some) if some else 0
            return max((abs(s - middle) for _, s in some), default=0), middle, some

        _, middle, steps = min(against(0), against(tone.fast), key=lambda x: x[0] + abs(x[1]))
        found["against_the_clock"] = round(-middle, 3)
        if abs(middle) > lost.SAME_S:
            wrong.append(f"the call's file is {abs(middle):.2f} s off the clock")
        off = next((s for s in steps if abs(s[1] - middle) > MOVED_S), None)
        if off:
            wrong.append(f"the call's sound is {abs(off[1] - middle):.2f} s out of its place at {off[0]:.0f} s")
    if len(sure) * READING * lost.PIECE_S < 0.9 * (last - first - sum(b - a for a, b, _ in losses)):
        why.append("the pitch could not be read for a tenth of the time")

    # Everything that is missing, or may be.
    hiding = joined(hidden)
    unknown = sum(b - a for a, b in hiding)
    if any(b - a > MOST_S for a, b in hiding):
        why.append(f"another sound hid the tone for {unknown:.1f} s")
    small = [b - a + cut for a, b, cut in losses if b - a + cut <= MOST_S]
    total = sum(b - a + cut for a, b, cut in losses) + unknown
    share = total / (last - first)
    found["small"] = {"count": len(small), "ms": round(sum(small) * 1000, 1)}
    found["missing"] = {"seconds": round(total, 3), "of_it_repaired": round(repaired, 3), "percent": round(share * 100, 3)}
    if share > lost.MOST_SHARE:
        why.append("over 1 % of the call's time is missing in all")
    # The marks count what is torn whole, also where the tone in it is strong enough for the reader, and a late start.
    late = first if first > lost.START_S else 0
    sizes = [late] + [b - a + sum(cut for x, y, cut in losses if a <= x and y <= b) for a, b in joined([(a, b) for a, b, _ in losses] + torn)]
    whole = joined([(a, b) for a, b, _ in losses] + torn + hiding)
    all_of_it = late + sum(b - a for a, b in whole) + sum(cut for _, _, cut in losses)
    covered = last - max(tone.made[0][0], 0) >= minutes * 60
    found["marks"] = marks(sizes, all_of_it / (last - first + late) * 100, torn, [s[:2] for s in torn_swaps], harm, covered)
    return found


def marks(sizes, percent, torn, swaps, harm, covered):
    """The proof that opening a torn recording again helps, by the marks set before it ran. It says nothing of the verdict.
    `covered`: the tone played for all the minutes. Harm is harm also when it did not."""
    longest = max(sizes, default=0)
    if harm:
        word = "HARM"
    elif not torn or not covered:
        word = "NO ANSWER"
    elif percent >= 10 or any(b - a > 10 for a, b in torn):
        word = "DOES NOT HELP"
    elif longest <= 10 and percent <= 3:
        word = "BETTER"
    else:
        word = "IN BETWEEN"
    return {"word": word, "longest_hole": round(longest, 2), "missing_percent": round(percent, 2), "harm": harm,
            "torn": [(round(a, 2), round(b, 2)) for a, b in torn], "torn_swaps": [(round(a, 2), round(b, 2)) for a, b in swaps]}


def proof(found):
    """The marks in words, one a line."""
    m = found.get("marks")
    if not m:
        return ["MARKS OF THE PROOF: NO ANSWER: the call's sound was not read"]
    torn = ", ".join(f"{a:.1f}-{b:.1f} s ({b - a:.1f} s)" for a, b in m["torn"])
    swaps = ", ".join(f"since {a:.2f} s, opened at {b:.2f} s" for a, b in m["torn_swaps"])
    return [f"MARKS OF THE PROOF: {m['word']} (this is not the verdict)",
            f"longest hole: {m['longest_hole']:.2f} s", f"missing in all: {m['missing_percent']:.2f} %",
            f"torn stretches: {len(m['torn'])}" + (f": {torn}" if torn else ""),
            f"torn swaps: {len(m['torn_swaps'])}" + (f": {swaps}" if swaps else "") + f"; harm: {len(m['harm'])}"
            + "".join(f", at {at:.2f} s" for at in m["harm"])]


def told(found):
    """The verdict and the exit status."""
    if found["call"] or found["wrong"]:
        return "NOT WHOLE", 1
    if found["why"]:
        return "NOT MEASURED", 3
    return ("REPAIRED" if found["repaired"] else "WHOLE"), 0


def main(meetings, begin, end, tone_log, app_log, minutes):
    folder, started = find(meetings, float(begin), float(end))
    clocks = [time.time() - time.clock_gettime(c) for c in (time.CLOCK_UPTIME_RAW, time.CLOCK_MONOTONIC_RAW)]
    files = [os.path.join(folder, name) for name in ("them.wav", "me.wav")]
    found = judge(*files, started, os.stat(files[0]).st_mtime, tone_log, app_log, *clocks, float(minutes))
    verdict, code = told(found)
    print(json.dumps({"verdict": verdict, "meeting": os.path.basename(folder), **found, "proof": proof(found)}))
    return code


if __name__ == "__main__":
    try:
        sys.exit(main(*sys.argv[1:]))
    except (OSError, EOFError, ValueError, KeyError, TypeError, wave.Error) as e:
        print(f"candidate: {e}", file=sys.stderr)
        sys.exit(2)
