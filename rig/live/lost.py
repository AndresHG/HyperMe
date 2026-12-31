"""What was lost of the call's sound, whose fault it is, and whether HyperMe had it back (issue 1630).

    python3 -I rig/live/lost.py call THEM.wav ME.wav STARTED_MS HEARD.wav HEARD.jsonl APP.log CLOCK APP_CLOCK HZ ME_HZ
    python3 -I rig/live/lost.py frozen THEM.wav ME.wav STARTED_MS APP.log CLOCK APP_CLOCK FROM TO THEM_HZ ME_HZ
    python3 -I rig/live/lost.py both THEM.wav STARTED_MS HEARD.wav HEARD_AT CLOCK
    python3 -I rig/live/lost.py whole THEM.wav

On GitHub's Macs macOS may stop giving a program's sound to every recording already open, for good, after a
short break of all sound (run 52463513654): from then on both HyperMe's file and the one of the program that
listens beside it hold exact zeros. HyperMe then opens its own again, and says so in its log (SWAP).

`call` reads each hole of the call's file, in samples. It is a repaired death when HyperMe's log has a swap
beside it, the tone is back within BACK_S, and the other program's own recording went to exact zeros at the same
moment. Every other hole is in `wrong`, which is red; so are a swap of a recording that the other program still
heard, and a loss of both beside a break with no swap. Prints one JSON object: `repaired`, the holes; `seconds`,
the whole seconds they touch, whose own sound was judged here; `wrong`, in words; and what `both` prints.

macOS also gives a recording torn: some ms of exact zeros in every block, for a minute and more. HyperMe opens it
again for that too, and says so (TORN). That excuses what is missing from its "torn since" to the tone's return, and
only when that is one tear, the tone is back within BACK_S of its first zeros, HyperMe opened it with the fifth crumb and not later, and the
other program's recording was torn or lost at the same moment. A torn stretch outside that is in `wrong`, and so is an
opening for a tear where HyperMe's own file has no CRUMBS in the TORN_S before it, or had its sound back for SAME_S:
that one begins with HARM.

A hosted Mac also drops all sound for some ms, which loses no recording. Such a break is the machine's own fault,
seen by a witness, and passes in both files, up to MOST_MS: the other program told it at that moment and had the
call's tone right before and after, with no zeros; and each file has only a cut there, whose zeros are no more than
the breaks not yet filled in add up to. HyperMe fills them once they are over 50 ms together, when it next looks: up
to LATE_S after the cut itself. A cut without zeros does not show how much is missing, only that it is under 50 ms.
`small` says how many there were and how long; in over MOST_SHARE of the time in which the call's tone is due,
`much`, nothing is proven. The hole of a repaired death does not count for that. `me_seconds` are ME.wav's seconds
with such cuts and nothing else; the rest of that file is for tones.py to judge. A cut that nobody told is excused in neither, and on a
whole second, where tones.py cannot see it, it is in `wrong`.
`frozen` has no witness, so any hole beside the hold is red there.

`both` says whether the Mac itself lost it for good: THEM.wav goes to exact zeros and stays there to its end,
and HEARD.wav does the same at the same instant: `both`, `them` and `heard` (the second of each file at which it
was lost) and `why` when it was not that. In `call` it is so only when the other program logged no break beside it.

`frozen` reads a recording in which the Mac's sound was held from FROM to TO, with no other program recording:
`bit`, whether that lost HyperMe the call's sound; `swaps`; `back`, how long the tone was away; `wrong`.

`whole` is run by hand on the 20-minute recording with a tone, the proof that the call's side is kept to the
end when no hosted Mac could give it: prints `whole` and the stretches of exact zeros of 100 ms or more.

STARTED_MS is when the meeting began, by the wall clock; CLOCK the wall clock less the clock of `streams.py now`,
by which HEARD_AT, FROM, TO and HEARD.jsonl (rig/probe/meet/Meet.swift) count. The app's line counts by another
clock, which goes on while the Mac sleeps (CLOCK_MONOTONIC_RAW): APP_CLOCK is the wall clock less that one. A swap
outside the recording is in `elsewhere`, by its seconds from the start; before it, only a wrong clock can put one.
Only numbers leave the files. Exit status 1 when a recording cannot be read; HEARD's log or the app's line unread
is in `wrong`.
"""
import array
import json
import math
import re
import sys
import wave

# Two recordings of one moment: 0.15 s apart in that run, of which 0.17 s was the break itself.
SAME_S = 0.5
# Less than this at the end is how any call ends: the verdicts allow it already.
LOST_S = 3
# The shortest stretch of zeros that counts as silence, and what a start and an end may take.
SILENT_S = 0.1
START_S = 3
END_S = 2
# A tone never gives this much of exact zeros: the shortest hole. And the shortest break: the app's rule is over
# 5 ms, and its line has whole ones.
HOLE_S = 0.005
BREAK_MS = 5
# Two holes with less sound than this between them are one: a dying recording gives crumbs of 10 ms.
CRUMB_S = 0.05
# HyperMe's promise, and how long the other program's silence has to last to vouch for a death.
BACK_S = 2
ALSO_S = 0.3
# A freeze of 0.2 s broke all sound for 0.21 to 0.35 s (run 52475521136): what the microphone may lack for it.
FREEZE_S = 0.6
# How far before the hold a break of it may begin, by two clocks.
HELD_S = 0.1
# The pieces in which the sound around a hole is judged, and the level of tones.py.
PIECE_S = 0.05
FLOOR_DB = -50

# The longest single break that passes, and the most of the call's time that all of them may take.
MOST_MS = 100
MOST_SHARE = 0.01
# A cut has no more than this of sound that is not the tone, and may miss this more than was told.
CUT_S = 0.01
# HyperMe's rule for a torn recording: this many crumbs within so many seconds. Its "since" is the oldest of the LAST
# so many when it looks, which it does each 100 ms and some more, and a tear has 94 crumbs a second: so the file's own
# first crumb of that tear may be this much earlier. BACK_S is what holds how much is lost. A piece of zeros of just
# ZEROS_S in what macOS gave may be a sample shorter in the file, and is none here.
CRUMBS = 5
TORN_S = 5
LEAD_S = 0.25
# HyperMe lets this much be missing before it fills it in, at its next look, one each 0.1 s.
SLACK_S = 0.05
LATE_S = 0.15
# This much exact zeros is no part of a tone.
ZEROS_S = 0.001

# The app's two lines for the times it opens the call's recording again: the one place that knows their words. Moments
# are ms of CLOCK_MONOTONIC_RAW; the first is where the sound stopped, or the first crumb of a torn one came.
NUMBER = r"(\d+(?:\.\d+)?)"
OPENED_SAID = "the others' recording"
TORN = re.compile(rf"meeting: {OPENED_SAID} is torn since {NUMBER}, opening it again at {NUMBER}\s*$")
SWAP = re.compile(
    rf"meeting: {OPENED_SAID} went silent after a break of {NUMBER} ms at {NUMBER}, opening it again at {NUMBER}, {NUMBER} ms not heard so far\s*$")


def sound(path):
    """The file's rate and samples."""
    with wave.open(path, "rb") as f:
        if (f.getsampwidth(), f.getnchannels()) != (2, 1):
            raise ValueError("not 16-bit mono")
        rate = f.getframerate()
        samples = array.array("h", f.readframes(f.getnframes()))
    if not samples:
        raise ValueError("no sound at all")
    return rate, samples


def stretches(rate, samples, least):
    """The stretches of exact zeros of `least` seconds or more."""
    found, since = [], None
    for i, s in enumerate(samples):
        if s == 0:
            if since is None:
                since = i
        elif since is not None:
            found.append((since / rate, i / rate))
            since = None
    if since is not None:
        found.append((since / rate, len(samples) / rate))
    return [(a, b) for a, b in found if b - a >= least]


def zeros(path):
    """The file's length in seconds and its stretches of exact zeros of SILENT_S or more."""
    rate, samples = sound(path)
    return len(samples) / rate, stretches(rate, samples, SILENT_S)


def joined(silent):
    """Those stretches of zeros, with the ones that have only a crumb between them as one."""
    found = []
    for a, b in silent:
        if found and a - found[-1][1] < CRUMB_S:
            found[-1] = (found[-1][0], b)
        else:
            found.append((a, b))
    return found


def holes(rate, samples):
    """The stretches without sound, crumbs and all."""
    return joined(stretches(rate, samples, HOLE_S))


def crumbs_of(silent):
    """The pieces of sound under CRUMB_S between two of those zeros: where the zeros before begin, and the piece."""
    return [(a, b, c) for (a, b), (c, _) in zip(silent, silent[1:]) if c - b < CRUMB_S]


def mended(silent, since, opened, after):
    """What a torn recording opened again excuses in the file with those zeros of ZEROS_S: from, to, and what is wrong
    with it, or None. That is one tear, the one with the last crumb before the opening, and the silence that goes on from
    it. `after`: the sound until then was dealt with by an opening before, and says nothing here. It is harm where the
    sound was good, and silence is not: so what counts is how far that tear goes on, and all its crumbs."""
    crumbs = [c for c in crumbs_of(silent) if c[1] >= after]
    before = [c for c in crumbs if c[2] <= opened + HELD_S]
    first, back = next(((a, b) for a, b in joined(silent) if before and a <= before[-1][0] < b), (0, 0))
    recent = [c for c in before if c[2] >= opened - TORN_S - HELD_S or c[0] >= first]
    if len(recent) < CRUMBS or back < opened - SAME_S:
        return since, opened, f"HARM: HyperMe opened its recording again as torn at {opened:.2f} s, and its file was not torn right before"
    begin = since - LEAD_S
    ends = [to for _, _, to in crumbs if to > begin]
    if any(a >= first and to <= begin for a, _, to in crumbs):
        why = f"the call's sound was torn from {first:.2f} s, before the {since:.2f} s that HyperMe says"
    elif len(ends) < CRUMBS or opened - ends[CRUMBS - 1] > SAME_S:
        why = f"HyperMe left the call's sound torn {said(first, opened)}"
    elif back - first > BACK_S:
        why = f"the call's sound was away {said(first, back)}, over {BACK_S} s, though HyperMe opened its torn recording again"
    else:
        why = None
    return max(first, begin), back, why


def torn_swaps(silent, swaps):
    """Takes the openings of a torn recording out of `swaps`: since when, the opening, and what `mended` says of it."""
    found, after = [], 0
    for swap in sorted(swaps, key=lambda s: s[2]):
        ms, since, opened = swap
        back = opened
        if ms == 0:
            swaps.remove(swap)
            a, b, why = mended(silent, since, opened, after)
            found.append((since, opened, a, b, why))
            back = opened if why else b
        after = max(after, back)
    return found


def left_torn(silent, excused, end):
    """The torn stretches that are in nothing `excused`, by the app's own rule for one."""
    crumbs = [c for c in crumbs_of(silent) if not any(c[2] >= a and c[1] <= b for a, b in excused)]
    torn = []
    for one, fifth in zip(crumbs, crumbs[CRUMBS - 1:]):
        if fifth[2] - one[2] <= TORN_S:
            if torn and one[0] <= torn[-1][1]:
                torn[-1] = (torn[-1][0], fifth[2])
            else:
                torn.append((one[0], fifth[2]))
    return [(a, b) for a, b in torn if b > START_S and a < end - END_S]


def beyond(out, a, b):
    """The holes in `out` without what of them is between `a` and `b`."""
    return [(x, y) for x, y in out if y <= a or x >= b] + [(x, a) for x, y in out if x < a < y]


def lost_by_both(end, silent, heard):
    """`silent`: the call's file's; `heard`: the other's, by the call's file's seconds, and its own second."""
    if not silent or silent[-1][1] != end or silent[-1][0] == 0 or end - silent[-1][0] < LOST_S:
        return {"both": False, "why": "the call's file does not go silent for good"}
    lost = silent[-1][0]
    for a, b, own in heard:
        if own > 0 and abs(a - lost) <= SAME_S and b >= end - SAME_S:
            return {"both": True, "them": round(lost, 3), "heard": round(own, 3)}
    return {"both": False, "them": round(lost, 3), "why": "the other recording did not lose it then, for good"}


def both(them, started_ms, heard, heard_at, clock):
    # Where the same moments are in the other file.
    shift = started_ms / 1000 - clock - heard_at
    return lost_by_both(*zeros(them), [(a - shift, b - shift, a) for a, b in zeros(heard)[1]])


def whole(path):
    end, silent = zeros(path)
    inside = [(round(a, 2), round(b, 2)) for a, b in silent
              if not (a == 0 and b <= START_S) and not (b == end and end - a <= END_S)]
    return {"whole": not inside, "seconds": round(end, 1), "silent": inside}


def swaps_of(path, start, end):
    """The swaps of the recording from `start` to `end`, by the app's clock: the break in ms, where it began, and the
    opening; and where those outside it were. That of a torn one has 0 ms, and where the tear began."""
    try:
        with open(path, encoding="utf-8") as f:
            said = [line for line in f if OPENED_SAID in line]
    except FileNotFoundError:
        # The app writes it with its first warning, and a swap is one.
        return [], []
    found, elsewhere = [], []
    for line in said:
        m, torn = SWAP.search(line), TORN.search(line)
        if not m and not torn:
            raise ValueError("the app's line of a recording opened again is not one of the two that are known")
        ms, at, opened = map(float, (0, torn[1], torn[2]) if torn else (m[1], m[2], m[3]))
        at, opened = at / 1000, opened / 1000
        if start - SAME_S <= at <= end:
            found.append((ms, at - start, opened - start))
        else:
            elsewhere.append(round(at - start, 1))
    return found, elsewhere


class Heard:
    """The other program's recording. Its file has no hole for a break, so its log says where each moment is."""

    def __init__(self, path, log):
        with open(log, encoding="utf-8") as f:
            said = [json.loads(line) for line in f]
        first = [r["at"] for r in said if r["ev"] == "tap_first"]
        self.breaks = [(r["at"], r["ms"], r["frame"]) for r in said if r["ev"] == "break"]
        told = [r for r in said if r["ev"] == "breaks"]
        if len(first) != 1 or len(told) != 1:
            raise ValueError("it does not say when it began, or that it told every break")
        if told[0]["count"] != len(self.breaks) or told[0]["untimed"] != 0:
            raise ValueError("a break is missing from it, or a block had no time")
        self.first = first[0]
        self.rate, self.samples = sound(path)
        self.silent = [(self.when(a, False), self.when(b, True), a, b)
                       for a, b in stretches(self.rate, self.samples, HOLE_S)]

    def when(self, second, after):
        """That second of the file by the clock; a break just there comes before it, or `after`."""
        frame = round(second * self.rate)
        return self.first + second + sum(ms for _, ms, f in self.breaks if f < frame or (after and f == frame)) / 1000

    def lost_at(self, when, hz):
        """Whether it had the tone and went to exact zeros then, for ALSO_S at least."""
        late = SAME_S + (self.broke_at(when) or 0) / 1000
        for a, _, own, to in self.silent:
            if -SAME_S <= a - when <= late and to - own >= ALSO_S and own >= PIECE_S:
                last = self.samples[round((own - PIECE_S) * self.rate):round(own * self.rate)]
                if level(last, self.rate, hz)[0] >= FLOOR_DB:
                    return True
        return False

    def torn_at(self, when, hz):
        """Whether it had the tone and began to be torn then, by the app's own rule for one."""
        crumbs = [c for c in crumbs_of(stretches(self.rate, self.samples, ZEROS_S)) if self.when(c[1], False) >= when - SAME_S]
        if len(crumbs) < CRUMBS or crumbs[CRUMBS - 1][2] - crumbs[0][2] > TORN_S or self.when(crumbs[0][0], False) > when + SAME_S:
            return False
        zeros = round(crumbs[0][0] * self.rate)
        return self.whole_tone(self.samples[max(0, zeros - round(PIECE_S * self.rate)):zeros], hz)

    def broke_at(self, when):
        """The longest break that it told there: SAME_S from its end, as in the app's rule."""
        return max((ms for at, ms, _ in self.breaks if ms >= BREAK_MS and near(when, at, ms)), default=None)

    def small(self, hz):
        """The breaks of up to MOST_MS with the tone right before and after, and no zeros: when, and how long."""
        size, frames = round(PIECE_S * self.rate), [0, *(f for _, _, f in self.breaks), len(self.samples)]
        found = []
        for (at, ms, f), before, after in zip(self.breaks, frames, frames[2:]):
            sides = self.samples[max(before, f - size):f], self.samples[f:min(after, f + size)]
            if BREAK_MS <= ms <= MOST_MS and all(self.whole_tone(side, hz) for side in sides):
                found.append((at, ms))
        return found

    def whole_tone(self, piece, hz):
        return len(piece) >= CUT_S * self.rate and level(piece, self.rate, hz)[0] >= FLOOR_DB \
            and not stretches(self.rate, piece, ZEROS_S)

    def silent_at(self, when):
        """Whether it had been without any sound since before then."""
        return any(a < when - SAME_S and b > when for a, b, _, _ in self.silent)


def near(when, at, ms):
    """Whether that moment is beside the break of `ms` that began `at`."""
    return at - SAME_S <= when <= at + ms / 1000 + SAME_S


def level(piece, rate, hz):
    """The tone's level in dB of full scale, as tones.py has it, and whether there is another sound as loud."""
    k = 2 * math.cos(2 * math.pi * hz / rate)
    a = b = 0.0
    for s in piece:
        a, b = s + k * a - b, a
    amplitude = 2 * math.sqrt(max(a * a + b * b - k * a * b, 0.0)) / len(piece) / 32768
    rest = sum(s * s for s in piece) / len(piece) / 32768**2 - amplitude**2 / 2
    return 20 * math.log10(max(amplitude, 1e-8)), rest >= 10 ** (FLOOR_DB / 10) / 2


def pieces(rate, samples, out, begin, end):
    """The whole pieces from `begin` to `end` that are a piece away from every hole in `out`."""
    size = round(PIECE_S * rate)
    for i in range(round(begin * rate), min(round(end * rate), len(samples)) - size + 1, size):
        a, b = i / rate, (i + size) / rate
        if all(b <= x - PIECE_S or a >= y + PIECE_S for x, y in out):
            yield a, samples[i:i + size]


def due(out, end):
    """From when to when the tone is due: without the zeros at the start and at the end."""
    first = out[0][1] if out and out[0][0] == 0 and out[0][1] <= START_S else 0
    return first, out[-1][0] if out and out[-1][1] == end else end


def cuts(rate, samples, hz, first, last):
    """Where the tone does not simply go on: from, to, how much of it is zeros, and whether it is a cut and no more."""
    # Three samples of a tone always fit together in this way; any other sound, and a jump, do not.
    k, least = 2 * math.cos(2 * math.pi * hz / rate), max(10, max(map(abs, samples)) / 100)
    edge = round(ZEROS_S * rate)
    begin, stop = round(first * rate) + edge, round(last * rate) - edge
    marks = [(i, i + 1, 0) for i in range(max(begin, 1), stop - 1)
             if abs(samples[i + 1] - k * samples[i] + samples[i - 1]) > least]
    for a, b in stretches(rate, samples, ZEROS_S):
        a, b = round(a * rate), round(b * rate)
        if a >= begin and b <= stop:
            marks.append((a, b, b - a))
    # Two marks just under CUT_S apart are one, and it is that long and the marks themselves.
    found = []
    for a, b, silent in sorted(marks):
        if found and a - found[-1][1] < CUT_S * rate:
            found[-1] = [found[-1][0], max(b, found[-1][1]), found[-1][2] + silent]
        else:
            found.append([a, b, silent])
    return [(a / rate, b / rate, silent / rate, b - a - silent <= CUT_S * rate + edge) for a, b, silent in found]


def explained(found, small):
    """Those of the cuts that are breaks the other program told, one for each, or the filling right after one, and have
    no more zeros than was missing. Any other zeros, a dictation's too, fill nothing in."""
    left, passed, filled = list(small), [], 0
    for cut in found:
        a, b, silent, alone = cut
        late = silent > SLACK_S and bool(passed) and a - passed[-1][1] <= LATE_S
        told = None if late else next((x for x in left if near(a, *x)), None)
        # Of the breaks before this moment's no more than the slack can still be missing.
        recent = a - SAME_S - LATE_S
        before = sum(ms for at, ms in small if at < recent) / 1000 - filled
        owed = min(before, SLACK_S) + sum(ms for at, ms in small if recent <= at <= a + SAME_S) / 1000
        if (late or told) and alone and silent <= owed + CUT_S:
            if told:
                left.remove(told)
            passed.append(cut)
            filled += silent
    return passed


def unseen(found, passed, out, told):
    """The first cut on a whole second, where two of the windows of tones.py meet, that is nobody's: not `told`, and not
    beside a hole, as that of a stream that has just begun is."""
    return next((a for a, b, silent, alone in found if (a, b, silent, alone) not in passed
                 and int(b + PIECE_S) > int(a - PIECE_S) and not told(a)
                 and not any(a < y + PIECE_S and b > x - PIECE_S for x, y in out)), None)


def touches(cut, a, b):
    return cut[0] < b and cut[1] > a


def strange_in(second, rate, samples, hz, out, found, passed):
    """Where in that second there is anything but the tone, the holes in `out` and the cuts that pass."""
    for cut in found:
        if cut not in passed and touches(cut, second, second + 1) and not any(touches(cut, a - PIECE_S, b + PIECE_S) for a, b in out):
            return cut[0]
    for at, piece in pieces(rate, samples, out + [(a, b) for a, b, _, _ in passed], second, second + 1):
        db, strange = level(piece, rate, hz)
        if db < FLOOR_DB or strange:
            return at
    return None


def seconds_of(passed):
    return sorted({n for a, b, _, _ in passed for n in range(int(a), int(b) + 1)})


def at_start_or_end(a, b, end):
    return (a == 0 and b <= START_S) or (b == end and end - a < LOST_S)


def beside(swaps, a, b):
    """Takes out of `swaps` the one that belongs to the hole from `a` to `b`: a break beside its start, opened in it."""
    for swap in swaps:
        ms, at, opened = swap
        if ms >= BREAK_MS and near(a, at, ms) and at <= opened <= b + SAME_S:
            swaps.remove(swap)
            return swap
    return None


def belongs(a, b, broke, death, _, swap, also):
    """Whether the hole from `a` to `b` is the break itself of the repaired death that is the next hole."""
    return bool(swap and also and near(death, a, broke) and abs(swap[1] - a) <= SAME_S and b - a <= broke / 1000 + CRUMB_S)


def said(a, b):
    return f"from {a:.2f} to {b:.2f} s"


def call(them, me, started_ms, heard, heard_log, app_log, clock, app_clock, hz, me_hz):
    start = started_ms / 1000 - clock
    rate, samples = sound(them)
    end = len(samples) / rate
    out = holes(rate, samples)
    found = {"both": False, "why": "nothing was lost for good", "repaired": [], "seconds": [], "me_seconds": [], "wrong": []}
    wrong = found["wrong"]
    my_rate, my_samples = sound(me)
    my_end, my_out = len(my_samples) / my_rate, holes(my_rate, my_samples)
    first, last = due(out, end)
    all_cuts, my_cuts = cuts(rate, samples, hz, first, last), cuts(my_rate, my_samples, me_hz, *due(my_out, my_end))

    def judge_unseen(passed, my_passed, told):
        for name, at in (("the call's", unseen(all_cuts, passed, every_hole, told)),
                         ("the user's", unseen(my_cuts, my_passed, my_out, told))):
            if at is not None:
                wrong.append(f"{name} file has a cut at {at:.2f} s that the other program did not tell")

    every_hole = out
    try:
        own = started_ms / 1000 - app_clock
        swaps, found["elsewhere"] = swaps_of(app_log, own, own + end)
    except (OSError, ValueError) as why:
        wrong.append(f"the app's log cannot be read: {why}")
        return found
    try:
        other = Heard(heard, heard_log)
    except (OSError, EOFError, ValueError, KeyError, TypeError, wave.Error) as why:
        # With no hole there is nothing to excuse; any cut is in the digits of tones.py, but for these.
        judge_unseen([], [], lambda _: False)
        if not swaps and all(at_start_or_end(a, b, end) for a, b in out):
            return found
        wrong.append(f"sound was lost, and the other program's recording or its breaks cannot be read: {why}")
        return found
    found["breaks"] = len(other.breaks)
    # First what was opened again as torn: what that excuses is no hole or cut for the rest.
    silent = stretches(rate, samples, ZEROS_S)
    for _, _, a, b, why in torn_swaps(silent, swaps):
        if why:
            wrong.append(why)
        elif not other.torn_at(start + a, hz) and not other.lost_at(start + a, hz):
            wrong.append(f"HyperMe opened its torn recording again {said(a, b)}, and the other program still heard the call, or had lost it before")
        elif b < end:
            found["repaired"].append((round(a, 3), round(b, 3)))
            found["seconds"] += range(int(a - PIECE_S), int(b + PIECE_S) + 1)
            every_hole = sorted([*beyond(every_hole, a, b), (a, b)])
            out = beyond(out, a, b)
    small = [(at - start, ms) for at, ms in other.small(hz) if first <= at - start <= last]
    total = sum(ms for _, ms in small)
    found["small"] = {"count": len(small), "ms": round(total, 1), "percent": round(total / 10 / max(last - first, 0.001), 2)}
    found["much"] = total / 1000 > MOST_SHARE * (last - first)
    passed, my_passed = explained(all_cuts, small), explained(my_cuts, small)
    judge_unseen(passed, my_passed, lambda at: other.broke_at(start + at) is not None)
    out = [(a, b) for a, b in out if {cut in passed for cut in all_cuts if touches(cut, a, b)} != {True}]
    theirs = [(a, b, beside(swaps, a, b), other.lost_at(start + a, hz)) for a, b in out]
    for i, (a, b, swap, also) in enumerate(theirs):
        broke = other.broke_at(start + a)
        # The sound may go on for a moment between the break and the death: then the break is a hole of its own.
        if not swap and broke is not None and i + 1 < len(theirs) and belongs(a, b, broke, *theirs[i + 1]):
            theirs[i + 1] = (a, *theirs[i + 1][1:])
            continue
        if swap and not also:
            why = "had lost the call before and cannot vouch for it" if other.silent_at(start + a) else "still heard the call"
            wrong.append(f"HyperMe opened its recording again {said(a, b)}, and the other program {why}")
        elif at_start_or_end(a, b, end):
            continue
        elif not swap:
            for_good = lost_by_both(end, [(a, b)], [(x - start, y - start, own) for x, y, own, _ in other.silent])
            if for_good["both"] and broke is None:
                found.update(for_good)
                del found["why"]
            elif also and broke is not None:
                wrong.append(f"both lost the call's sound {said(a, b)} beside a break of {broke} ms, and HyperMe did not open its recording again")
            else:
                told = f"a break of {broke} ms" if broke is not None else "no break"
                wrong.append(f"the call's sound is missing {said(a, b)}, and the other program told {told} there")
        elif b == end:
            wrong.append(f"the call's sound never came back after {a:.2f} s, though HyperMe opened its recording again")
        elif b - a > BACK_S:
            wrong.append(f"the call's sound was away {said(a, b)}, over {BACK_S} s")
        else:
            found["repaired"].append((round(a, 3), round(b, 3)))
            found["seconds"] += range(int(a - PIECE_S), int(b + PIECE_S) + 1)
    for ms, at, _ in swaps:
        wrong.append(f"HyperMe opened its recording again for a break of {ms:g} ms at {at:.2f} s, where its file lost nothing")
    for a, b in left_torn(silent, found["repaired"], end):
        wrong.append(f"the call's sound is torn {said(a, b)}, and HyperMe left it so")
    found["seconds"] = sorted({*found["seconds"], *seconds_of(passed)})
    # What those seconds have beside the hole itself, since no digit of tones.py judges them.
    for n in found["seconds"]:
        at = strange_in(n, rate, samples, hz, every_hole, all_cuts, passed)
        if at is not None:
            wrong.append(f"beside a repaired hole or a break, at {at:.2f} s, there is not the call's tone alone")
    # Only the holes at the start and the end are nobody's fault here.
    ends = [(a, b) for a, b in my_out if at_start_or_end(a, b, my_end)]
    found["me_seconds"] = [n for n in seconds_of(my_passed) if strange_in(n, my_rate, my_samples, me_hz, ends, my_cuts, my_passed) is None]
    return found


def frozen(them, me, started_ms, app_log, clock, app_clock, freeze_from, freeze_to, them_hz, me_hz):
    start = started_ms / 1000 - clock
    begun, over = freeze_from - start, freeze_to - start
    rate, samples = sound(them)
    end = len(samples) / rate
    if not (START_S < begun < over < end - END_S - BACK_S):
        raise ValueError("the sound was not held inside the recording")
    out = holes(rate, samples)
    wrong = []
    own = started_ms / 1000 - app_clock
    swaps, elsewhere = swaps_of(app_log, own, own + end)
    # One of before the hold is not its doing.
    since = sum(at >= begun - HELD_S for _, at, _ in swaps)
    found = {"bit": since > 0, "swaps": since, "back": None, "holes": [(round(a, 3), round(b, 3)) for a, b in out], "elsewhere": elsewhere, "wrong": wrong}
    silent, excused = stretches(rate, samples, ZEROS_S), []
    for _, _, a, b, why in torn_swaps(silent, swaps):
        if why:
            wrong.append(why)
        else:
            out = beyond(out, a, b)
            excused.append((a, b))
            if found["back"] is None and b > begun:
                found["back"] = round(b - a, 3)
            if b == end:
                wrong.append(f"the call's sound never came back after {a:.2f} s")
    for a, b in out:
        swap, held = beside(swaps, a, b), begun - SAME_S <= a <= over + SAME_S
        if at_start_or_end(a, b, end):
            continue
        if b - max(a, begun) >= SAME_S:
            found["bit"] = True
        if held and found["back"] is None and b < end:
            found["back"] = round(b - a, 3)
        if swap or held:
            excused.append((a, b))
        if b == end:
            wrong.append(f"the call's sound never came back after {a:.2f} s")
        elif b - a > BACK_S:
            wrong.append(f"the call's sound was away {said(a, b)}, over {BACK_S} s")
        elif not swap and not (held and b - a < SAME_S):
            wrong.append(f"the call's sound is missing {said(a, b)}, and HyperMe did not open its recording again")
    for ms, at, _ in swaps:
        wrong.append(f"HyperMe opened its recording again for a break of {ms:g} ms at {at:.2f} s, where its file lost nothing")
    for a, b in left_torn(silent, excused, end):
        found["bit"] = found["bit"] or b > begun
        wrong.append(f"the call's sound is torn {said(a, b)}, and HyperMe left it so")
    for at, piece in pieces(rate, samples, out + excused, START_S, end - END_S):
        if level(piece, rate, them_hz)[0] < FLOOR_DB:
            wrong.append(f"the call's tone is not in its file at {at:.2f} s")
            break
    # The microphone's side: whole but for the break of all sound itself, once.
    rate, samples = sound(me)
    out, end = holes(rate, samples), len(samples) / rate
    held = [(a, b) for a, b in out if begun - SAME_S <= a <= over + SAME_S and b - a <= FREEZE_S][:1]
    for a, b in out:
        if (a, b) not in held and not (a == 0 and b <= START_S) and not (b == end and end - a <= END_S):
            wrong.append(f"the microphone's sound is missing {said(a, b)}")
    for at, piece in pieces(rate, samples, out, START_S, end - END_S):
        if level(piece, rate, me_hz)[0] < FLOOR_DB:
            wrong.append(f"the microphone's tone is not in its file at {at:.2f} s")
            break
    return found


if __name__ == "__main__":
    try:
        given = sys.argv[2:]
        if sys.argv[1] == "whole":
            answer = whole(given[0])
        elif sys.argv[1] == "both":
            answer = both(given[0], float(given[1]), given[2], float(given[3]), float(given[4]))
        elif sys.argv[1] == "call":
            answer = call(*given[:2], float(given[2]), *given[3:6], *map(float, given[6:8]), *map(int, given[8:10]))
        elif sys.argv[1] == "frozen":
            answer = frozen(*given[:2], float(given[2]), given[3], *map(float, given[4:8]), *map(int, given[8:10]))
        else:
            raise ValueError(f"no such question: {sys.argv[1]}")
        print(json.dumps(answer))
    except (OSError, EOFError, ValueError, TypeError, wave.Error, IndexError) as why:
        print(f"lost: {why}", file=sys.stderr)
        sys.exit(1)
