"""Who lost each piece of the call's sound in the sitting's 20 minutes on a hosted Mac (issue 1630): the machine,
macOS's recording of the Mac's sound, or HyperMe. Evidence beside rig/live/candidate.py, whose verdict it never changes.

    python3 -I rig/live/whose.py MEETINGS CANDIDATE.json TONE.jsonl WARNINGS.log HELD HELD.jsonl VOICE_HZ OUT.json

HELD is the folder of `meet hold` (rig/probe/meet/Meet.swift), which was open from before the meeting to after it:
`played`, what the Mac was really given to play, read with no recording of system sound; `tap-a` and `tap-b`, two such
recordings made as HyperMe's. The four are laid on one clock and read alike.

A stretch is one that candidate.py calls missing, over MOST_MS. For each recording it says what is inside, unjoined, by
slices of 10 ms: exact zeros, the tone, the tone cut in the middle or at another level, another sound and which; how
much was cut out; and for the three, the breaks, the blocks with no samples and those stamped back in time.

A recording has the hole when it lost all of what HyperMe lost there but 5 % of the stretch or 30 ms (`few`); it is
whole with no more than that lost; between the two it is `partly`. A hole up to 150 ms away is the same hole: the files
are not in step to the last sample. What HyperMe lost and every living recording of system sound has, over 100 ms, is
only HyperMe's, also when it is the end of a hole that all of them have. One of system sound that went to exact zeros for DEAD_S has died: it
counts for that stretch and for none after it, whatever it gives then (HyperMe opening its own may bring it back).
Prints lines to read; OUT.json has every number and run. Only numbers leave the files. Exit status 0 when it could
compare, 3 when not, 2 when something cannot be read.
"""
import array
import collections
import json
import math
import os
import statistics
import sys
import time
import wave

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import candidate  # noqa: E402
import lost  # noqa: E402

RATE, MOST_S = candidate.RATE, candidate.MOST_S
SLICE = RATE // 100
DEAD_S = 0.5
# In slices: how far from HyperMe's hole the same one may be in another file.
STEP = 15
TAPS = ("tap-a", "tap-b")
MACHINE, MACOS, ONE, OURS = "THE MACHINE", "MACOS", "MACOS, IN ONE RECORDING AND NOT IN ANOTHER", "ONLY HYPERME"
EITHER, MIXED, NOBODY, READER = "THE MACHINE OR MACOS", "MIXED", "NO WITNESS", "THE READER"
MEANS = {
    MACHINE: "the Mac did not play it",
    MACOS: "it was played, and the listener's recordings of system sound lost it too",
    ONE: "it was played, and one of the listener's two recordings lost it: macOS does this without HyperMe",
    OURS: "every living recording of the listener has it",
    EITHER: "the listener's recordings lost it too, and nothing says whether it was played",
    MIXED: "a witness lost a part of it",
    READER: "nothing is lost: by slices of 10 ms the tone is there",
    NOBODY: "no living recording of system sound beside HyperMe's",
}
KINDS = {"z": "exact zeros", "n": "no blocks came", "t": "the tone", "v": "the tone and the voice",
         "c": "the tone, cut in the middle", "l": "the tone at another level", "q": "nearly silent", "o": "another sound"}
# How much of a slice is lost.
GONE = collections.defaultdict(lambda: 1.0, t=0.0, v=0.0, c=0.5)


def less(spans, gaps):
    """`spans` without what of them is in `gaps`."""
    for x, y in gaps:
        spans = [s for a, b in spans for s in ((a, min(b, x)), (max(a, y), b)) if s[1] - s[0] >= lost.ZEROS_S]
    return spans


class Recording:
    """A recording by the meeting's seconds. `gaps`: where no blocks came; `odd`: what macOS did with its blocks."""

    def __init__(self, name, samples, tone, voice, begin=0.0, end=None, gaps=(), odd=()):
        self.name, self.samples, self.voice = name, samples, voice
        self.begin, self.end = begin, len(samples) / RATE if end is None else end
        self.gaps, self.odd = list(gaps), list(odd)
        silent = lost.stretches(RATE, samples, lost.ZEROS_S)
        self.zeros = less(silent, self.gaps)
        # HyperMe opens its own again, so only the others can be dead for good.
        self.dead = next((a for a, b in silent if sum(y - x for x, y in less([(a, b)], self.gaps)) >= DEAD_S), None)
        # From when it says nothing more, though it is no recording of system sound (`compare`).
        self.failed = None
        self.usual = self.level(tone)
        self.kinds = "".join(self.kind(i, tone) for i in range(len(samples) // SLICE)) if self.usual else ""
        self.sure, self.lost = [], [(0.0, self.end)]
        if self.usual:
            holes = [(a, min(b, self.end)) for a, b in lost.holes(RATE, samples) if a < self.end]
            first = holes[0][1] if holes and holes[0][0] == 0 else 0.0
            out = [(a, b) for a, b in holes if a > 0]
            seen = candidate.judged(samples, tone, first, self.end, out, {"other_sound": 0.0})
            if seen:
                self.sure = seen[2]
                self.lost = self.missing(([(0.0, first)] if first > lost.START_S else []) + out + seen[0])

    def missing(self, some):
        """What candidate.py calls missing, over MOST_S, as from, to: zeros, no tone, and time cut out."""
        found = candidate.joined(some)
        for (t, was), (u, now) in zip(self.sure, self.sure[1:]):
            if now - was > MOST_S and not any(a < u and b > t for a, b in found):
                found.append([t, u])
        return sorted((a, b) for a, b in found if b - a > MOST_S)

    def group(self, a, b):
        """From where to where its holes are that one hole of another file could be, STEP away on either side."""
        for x, y in self.lost + self.lost[::-1]:
            if x <= b + STEP / 50 and y >= a - STEP / 50:
                a, b = min(a, x), max(b, y)
        return a, b

    def level(self, tone):
        """How strong the tone is where it is alone."""
        strong = []
        for i in range(0, len(self.samples) // SLICE, 10):
            z, rest = candidate.wave_in(self.samples[i * SLICE:(i + 1) * SLICE], tone.pitch((i + 0.5) / 100))
            if abs(z) >= 32768 * 10 ** (lost.FLOOR_DB / 20) and rest < 0.05 * abs(z) ** 2:
                strong.append(abs(z))
        return statistics.median(strong) if len(strong) >= 10 else 0

    def kind(self, i, tone):
        piece, hz = self.samples[i * SLICE:(i + 1) * SLICE], tone.pitch((i + 0.5) / 100)
        if any(a <= (i + 0.5) / 100 < b for a, b in self.gaps):
            return "n"
        most, silent = candidate.THERE * self.usual, piece.count(0)
        if silent > SLICE * 0.9:
            return "z"
        z, rest = candidate.wave_in(piece, hz)
        least = 0.05 * self.usual**2
        if most <= abs(z) <= self.usual / candidate.THERE:
            if rest < least:
                return "t"
            if rest - abs(candidate.wave_in(piece, self.voice)[0]) ** 2 / 2 < least:
                return "v"
        for half in (piece[:SLICE // 2], piece[SLICE // 2:]):
            z_half, rest_half = candidate.wave_in(half, hz)
            if most <= abs(z_half) <= self.usual / candidate.THERE and rest_half < least:
                return "c"
        if silent > SLICE / 2:
            return "z"
        if sum(s * s for s in piece) / SLICE < 0.005 * self.usual**2:
            return "q"
        return "l" if rest < 0.05 * abs(z) ** 2 else "o"

    def covers(self, a, b):
        return self.usual and self.begin <= a + 0.05 and self.end >= b - 0.05

    def cut(self, a, b):
        """The seconds cut out between the last sure reading of the pitch before `a` and the first after `b`."""
        half = candidate.READING * lost.PIECE_S / 2
        before = [s for t, s in self.sure if a - 5 <= t <= a - half + 0.05]
        after = [s for t, s in self.sure if b + half - 0.05 <= t <= b + 5]
        return round(after[0] - before[-1], 3) if before and after else None

    def inside(self, a, b):
        """What is in it from `a` to `b`, with nothing joined."""
        i, j = int(a * 100 + 1e-6), min(max(math.ceil(b * 100 - 1e-6), int(a * 100) + 1), len(self.kinds))
        some, size = self.kinds[i:j], max(j - i, 1)
        count = collections.Counter(some)
        zeros = [(max(x, a), min(y, b)) for x, y in self.zeros if y > a and x < b]
        zeros = [(x, y) for x, y in zeros if y - x >= lost.ZEROS_S]
        long = [round((y - x) * 1000, 1) for x, y in zeros]
        runs, at = [], i
        for k in range(i + 1, j + 1):
            if k == j or self.kinds[k] != self.kinds[at]:
                runs.append((at / 100, k / 100, self.kinds[at]))
                at = k
        cut = self.cut(a, b)
        there = (count["t"] + count["v"] + count["c"] / 2) / size
        found = {
            "tone_there_percent": round(there * 100, 1),
            "ms_of": {KINDS[k]: n * 10 for k, n in count.most_common()},
            "zeros": {"count": len(long), "ms": round(sum(long), 1), "longest_ms": max(long, default=0), "lengths_ms": long,
                      "first_at": round(zeros[0][0], 3) if zeros else None},
            "cut_out_ms": None if cut is None else round(cut * 1000, 1),
            "lost_s": round((1 - there) * (j - i) / 100 + max(cut or 0, 0), 3),
            "blocks": [o for o in self.odd if a - 1 <= o["at"] <= b + 0.5],
            "other": self.others([r for r in runs if r[2] in "olq"]),
            "runs": runs,
        }
        found["shape"] = shape(found, b - a)
        return found

    def others(self, runs):
        """The strongest pitch in up to 40 slices that are not the tone, spread over all of them."""
        at = [i for x, y, _ in runs for i in range(round(x * 100), round(y * 100))]
        said = collections.Counter()
        for i in at[::max(1, len(at) // 40)]:
            piece = self.samples[i * SLICE:(i + 1) * SLICE]
            power = sum(s * s for s in piece) / SLICE
            hz, strong = max(((h, abs(candidate.wave_in(piece, h)[0]) ** 2 / 2) for h in range(100, 4001, 50)), key=lambda x: x[1])
            said[f"{hz} Hz" if strong > power / 2 else "no one pitch"] += 1
        return dict(said.most_common(4))


def shape(found, long):
    zeros, ms = found["zeros"], found["ms_of"]
    if zeros["longest_ms"] >= 800 * long:
        return "one long run of exact zeros"
    if (found["cut_out_ms"] or 0) > 1000 * long:
        return "a cut"
    if zeros["ms"] >= 500 * long:
        return f"{zeros['count']} runs of exact zeros with sound between"
    if found["tone_there_percent"] >= 95:
        return "the tone"
    if ms.get(KINDS["o"], 0) >= 500 * long:
        return "another sound"
    return "torn: " + ", ".join(f"{k} {n} ms" for k, n in ms.items())


def witness(name, folder, log, begun, end, tone, voice):
    """A recording of the listener's, laid on the meeting's clock; `begun` is the meeting's start by the listener's."""
    with open(log, encoding="utf-8") as f:
        said = [r for r in map(json.loads, f) if r.get("side") == name]
    held = [r for r in said if r["ev"] == "held"]
    if len(held) != 1:
        raise candidate.NotMeasured(f"'{name}' did not say how it ended")
    held, odd = held[0], [r for r in said if r["ev"] in ("break", "back", "empty")]
    told = collections.Counter(r["ev"] for r in odd)
    if held["full"] or held["untimed"] or (told["break"], told["back"], told["empty"]) != (held["breaks"], held["back"], held["empty"]):
        raise candidate.NotMeasured(f"'{name}' has blocks with no time, or did not tell them all: {held}")
    rate, raw = lost.sound(os.path.join(folder, name + ".wav"))
    if rate != 3 * RATE or len(raw) != held["frames"]:
        raise candidate.NotMeasured(f"'{name}' is not the file that it says")
    # Nothing in it is as high as 8000 Hz, so each third sample is enough, and zeros stay zeros.
    samples, gaps, filled = array.array("h", bytes(2 * round(end * RATE))), [], 0
    runs = [(0, held["at"])] + [(r["frame"], r["at"] + r["ms"] / 1000) for r in odd if r["ev"] != "empty"]
    for (f, at), (to, _) in zip(runs, runs[1:] + [(len(raw), 0)]):
        run, place = raw[f:to:3], round((at - begun) * RATE)
        if f and place > filled:
            gaps.append((filled / RATE, place / RATE))
        # What was stamped back in time goes over what was there.
        filled = max(filled, place + len(run)) if f else place + len(run)
        run = run[max(-place, 0):max(len(samples) - place, 0)]
        place = max(place, 0)
        samples[place:place + len(run)] = run
    where = [{"what": r["ev"], "at": round(r["at"] - begun, 3), **{k: r[k] for k in ("ms", "jump") if k in r}} for r in odd]
    begin, stop = held["at"] - begun, min(filled / RATE, end)
    gaps = [g for g in [(0.0, begin), *gaps, (stop, end)] if g[1] > g[0]]
    one = Recording(name, samples, tone, voice, begin, stop, gaps, where)
    one.faint = held["faint"]
    return one


def few(a, b):
    return max(0.03, 0.05 * (b - a))


class Beside:
    """What `one` has and lost of what `mine` lost from `a` to `b`, at the step between the two that fits best.

    Holes near each other have one step, so that one hole of `one` is not taken for two of them."""

    def __init__(self, mine, one, a, b):
        def lay(a, b, step):
            i = int(a * 100 + 1e-6)
            gone = [GONE[k] for k in mine.kinds[i:max(math.ceil(b * 100 - 1e-6), i + 1)]]
            theirs = [GONE[one.kinds[k]] if 0 <= k < len(one.kinds) else 0.0 for k in range(i + step, i + step + len(gone))]
            return i, gone, theirs, sum(max(x - y, 0) for x, y in zip(gone, theirs))

        near = mine.group(a, b)
        step = min(range(-STEP, STEP + 1), key=lambda s: (lay(*near, s)[3], abs(s)))
        self.i, self.gone, self.theirs, best = lay(a, b, step)
        gone = self.gone
        lost_too = sum(max(y - x, 0) for x, y in zip(gone, self.theirs)) / 100
        # Time cut out is in no slice.
        cuts = [max(x.cut(a, b) or 0, 0) for x in (mine, one)]
        self.cut = cuts[0] - cuts[1]
        self.has_s = best / 100 + max(self.cut - lost_too, 0) if self.cut > 0 else max(best / 100 + self.cut, 0)
        self.lost_s = sum(self.theirs) / 100 + cuts[1]
        whole, holed = self.lost_s <= few(a, b), self.has_s <= few(a, b)
        self.says = "partly" if whole == holed else "whole" if whole else "holed"


def state(one, mine, a, b):
    """What a recording of the listener's says of a stretch that `mine` lost: a Beside, or why it says nothing."""
    if isinstance(one, str):
        return one
    if not one.usual:
        return "it never heard the tone"
    if not one.covers(a, b):
        return "it was not open"
    if one.name in TAPS and one.dead is not None and one.dead < a - lost.SAME_S:
        return f"it had died at {one.dead:.2f} s"
    if one.failed is not None and one.failed < b:
        return f"HyperMe heard what this one did not at {one.failed:.2f} s"
    return Beside(mine, one, a, b)


def word(x):
    return x.says if isinstance(x, Beside) else x


def whose(played, taps):
    if played == "holed" and ("whole" in taps or "partly" in taps):
        # What a recording of system sound has was played.
        played = "a recording of system sound heard it, so this one had failed"
    if played == "holed":
        return MACHINE
    if "holed" in taps and "whole" in taps:
        return ONE
    if played == "partly" or "partly" in taps:
        return MIXED
    if "holed" in taps:
        return MACOS if played == "whole" else EITHER
    return OURS if "whole" in taps else NOBODY


def only_ours(a, b, taps):
    """The pieces, over MOST_S, that every living recording of system sound has and HyperMe lost, as from, to, seconds."""
    if not taps:
        return []
    if all(t.says == "whole" for t in taps):
        return [(a, b, min(t.has_s for t in taps))]
    first, gone = taps[0].i, taps[0].gone
    has = [max(x - max(y), 0) for x, y in zip(gone, zip(*(t.theirs for t in taps)))]
    found = []
    for p, q in candidate.joined([(k / 100, (k + 1) / 100) for k, x in enumerate(has) if x]):
        i, j = round(p * 100), round(q * 100)
        # Sound that a tap's file is short of is no sound that it has.
        seconds = sum(has[i:j]) / 100 + min(0, *(t.cut for t in taps))
        if seconds > MOST_S and all(sum(t.theirs[i:j]) / 100 <= few(p, q) for t in taps):
            found.append((first / 100 + p, first / 100 + q, seconds))
    return found


def compare(them, me, started, tone_log, app_log, clock, app_clock, folder, log, voice):
    """`started`: when the meeting's files were made, by the wall clock; the clocks as in candidate.judge."""
    tone = candidate.Tone(tone_log, clock - started)
    rate, samples = lost.sound(them)
    if rate != RATE:
        raise ValueError("not a file of HyperMe's, at 16000 a second")
    end = min(len(samples) / RATE, tone.made[-1][0])
    ours = Recording("hyperme", samples, tone, voice, 0.0, end)
    mine = lost.stretches(RATE, lost.sound(me)[1], lost.ZEROS_S)
    others = {}
    for name in ("played", *TAPS):
        try:
            others[name] = witness(name, folder, log, started - clock, end, tone, voice)
        except (OSError, EOFError, ValueError, KeyError, TypeError, wave.Error, candidate.NotMeasured) as e:
            others[name] = f"not read: {e}"
    swaps, _ = lost.swaps_of(app_log, started - app_clock, started - app_clock + end)
    glitches = []
    with open(app_log, encoding="utf-8", errors="replace") as f:
        for line in f:
            at, _, rest = line.partition("\t")
            if at.isdigit() and "\tmicrophone: " in rest:
                glitches.append(round(int(at) / 1000 - started, 2))
    found = {"stretches": [], "alone": [], "heard": {}, "seconds": round(end, 2)}
    for name, one in others.items():
        if isinstance(one, str) or not one.usual:
            found["heard"][name] = one if isinstance(one, str) else "it never heard the tone"
            continue
        odd = collections.Counter(o["what"] for o in one.odd)
        found["heard"][name] = {"from": round(one.begin, 2), "to": round(one.end, 2), "died_at": None if one.dead is None else round(one.dead, 2),
                                "breaks": odd["break"], "blocks_with_no_samples": odd["empty"], "blocks_back_in_time": odd["back"],
                                "too_faint_for_the_file": one.faint}
    if not isinstance(others["played"], str):
        played = others["played"]
        # A sound that HyperMe has for most of a hole of `played` was played: from there on that one is no witness.
        played.failed = next((a for a, b in played.lost if ours.usual and Beside(played, ours, a, b).has_s > max(few(a, b), played.inside(a, b)["lost_s"] / 2)), None)
    for a, b in ours.lost:
        inside = {"hyperme": ours.inside(a, b)}
        beside = {name: state(one, ours, a, b) for name, one in others.items()}
        says = {name: word(x) for name, x in beside.items()}
        for name, one in others.items():
            if not isinstance(one, str) and one.usual:
                inside[name] = one.inside(a, b)
        by = whose(says["played"], [says[t] for t in TAPS]) if inside["hyperme"]["lost_s"] > few(a, b) else READER
        taps = {t: beside[t] for t in TAPS if isinstance(beside[t], Beside)}
        found["stretches"].append({
            "from": round(a, 2), "to": round(b, 2), "whose": by, "says": says, "inside": inside, "few_s": round(few(a, b), 3),
            "taps_have_s": {t: round(x.has_s, 3) for t, x in taps.items()},
            "only_hyperme": [{"from": round(p, 2), "to": round(q, 2), "seconds": round(x, 3), "taps": len(taps),
                              "played": word(state(others["played"], ours, p, q))}
                             for p, q, x in (only_ours(a, b, list(taps.values())) if by != READER or inside["hyperme"]["lost_s"] > MOST_S else [])],
            # With 0 ms it was opened again because it was torn (lost.py).
            "opened_again": [{**({"break_ms": ms, "break_at": round(at, 2)} if ms else {"torn_since": round(at, 2)}), "opened_at": round(to, 2)}
                             for ms, at, to in swaps if a - 1 <= to <= b + 1],
            "microphone_warnings": sorted({g for g in glitches if a - 0.5 <= g <= b + 0.5}),
            "user_side_zeros_ms": round(sum(min(y, b) - max(x, a) for x, y in mine if y > a and x < b) * 1000, 1),
            "tone_not_made_ms": round(tone.missed(a, b) * 1000),
        })
    # The control: what one recording of the listener's lost by itself while HyperMe's own, or the other, was whole.
    for name, one in others.items():
        if isinstance(one, str) or not one.usual:
            continue
        for a, b in one.lost:
            if name in TAPS and one.dead is not None and a > one.dead + lost.SAME_S:
                break
            rest = {n: word(state(o, one, a, b)) for n, o in others.items() if n != name}
            rest["hyperme"] = word(state(ours, one, a, b))
            found["alone"].append({"in": name, "from": round(a, 2), "to": round(b, 2), "says": rest, "inside": one.inside(a, b)})
    found["answer"] = answer(found)
    return found


def answer(found):
    """The lines that say what it means. The coordinator's rule: only HyperMe has the hole, and 0.4 stops until it is fixed."""
    by = collections.defaultdict(list)
    for s in found["stretches"]:
        by[s["whose"]].append(s["to"] - s["from"])
    lines = [f"{who}: {len(long)} stretches, {sum(long):.1f} s: {MEANS[who]}" for who, long in by.items()]
    differ = [x for x in found["alone"] if x["in"] in TAPS and "whole" in [x["says"].get(t) for t in TAPS]]
    ours = [x for s in found["stretches"] for x in s["only_hyperme"]]
    more = [s for s in found["stretches"] if max(s["taps_have_s"].values(), default=0) > s["few_s"]]
    if ours or by[OURS]:
        lines.append(f"ONLY HYPERME HAS A HOLE, {sum(x['seconds'] for x in ours):.2f} s in all: HyperMe's fault, and 0.4 stops until it is fixed")
    elif not found["stretches"]:
        lines.append("NOT REPRODUCED: HyperMe lost nothing over 100 ms, so this run says nothing of who lost it before")
    elif by[MIXED] or by[NOBODY] or more:
        lines.append(f"NOT ANSWERED FOR ALL: {len(by[MIXED])} stretches are MIXED, {len(by[NOBODY])} have NO WITNESS, and in {len(more)} a living "
                     "recording of system sound has what HyperMe lacks: to be read by hand")
    else:
        lines.append("NOT HYPERME'S: in every stretch a recording that is not HyperMe's lost it too")
    if differ:
        lines.append(f"THE CONTROL: {len(differ)} times one of the listener's two recordings lost it and the other did not, "
                     f"{sum(x['to'] - x['from'] for x in differ):.1f} s: macOS spoils one recording by itself, with no HyperMe in it")
    elif all(isinstance(found["heard"].get(t), dict) for t in TAPS):
        lines.append("THE CONTROL: the listener's two recordings never differed while both lived")
    # The rig cuts a line at 400 characters.
    said = [f"{x['from']:.2f}-{x['to']:.2f} s: {x['taps']} taps{' + played' if x['played'] == 'whole' else ''}" for x in ours]
    return lines + ["LIVING WITNESSES OF WHAT ONLY HYPERME LOST: " + "; ".join(said[i:i + 9]) for i in range(0, len(said), 9)]


def told(found):
    for name, one in found["heard"].items():
        yield f"{name}: {one if isinstance(one, str) else json.dumps(one)}"
    for s in found["stretches"]:
        ours = "".join(f"; ONLY HYPERME {x['from']:.2f}-{x['to']:.2f} s, {x['seconds']:.2f} s" for x in s["only_hyperme"])
        yield f"{s['from']:.2f}-{s['to']:.2f} s: {s['whose']}; seconds that a living tap has and HyperMe lacks: {json.dumps(s['taps_have_s'])}{ours}"
        yield "  " + "; ".join(f"{n} {x}" for n, x in s["says"].items())
        for name, x in s["inside"].items():
            z = x["zeros"]
            yield (f"  {name}: {x['shape']}; tone {x['tone_there_percent']} %; zeros {z['count']} runs, {z['ms']} ms, longest {z['longest_ms']}"
                   f", first at {z['first_at']}; cut out {x['cut_out_ms']} ms; {x['ms_of']}; not the tone: {x['other']}; blocks {json.dumps(x['blocks'][:6])}")
        yield (f"  HyperMe's log: opened again {json.dumps(s['opened_again'])}; microphone warnings at {s['microphone_warnings']}; "
               f"the user's side has {s['user_side_zeros_ms']} ms of zeros; the tone's program did not make {s['tone_not_made_ms']} ms")
    for x in found["alone"]:
        yield f"lost in {x['in']}, {x['from']:.2f}-{x['to']:.2f} s: {x['inside']['shape']}; {x['says']}"
    yield from found["answer"]


def main(meetings, read, tone_log, app_log, folder, log, voice, out):
    with open(read, encoding="utf-8") as f:
        meeting = os.path.join(meetings, os.path.basename(json.load(f)["meeting"]))
    them, me = (os.path.join(meeting, name) for name in ("them.wav", "me.wav"))
    clocks = [time.time() - time.clock_gettime(c) for c in (time.CLOCK_UPTIME_RAW, time.CLOCK_MONOTONIC_RAW)]
    try:
        found = compare(them, me, os.stat(me).st_birthtime, tone_log, app_log, *clocks, folder, log, float(voice))
    except candidate.NotMeasured as e:
        print(f"NOT MEASURED: {e}")
        return 3
    with open(out, "w", encoding="utf-8") as f:
        json.dump(found, f)
    print(*told(found), sep="\n")
    if not any(isinstance(found["heard"][t], dict) for t in TAPS):
        print("NOT MEASURED: no recording of system sound beside HyperMe's")
        return 3
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(*sys.argv[1:]))
    except (OSError, EOFError, ValueError, KeyError, TypeError, wave.Error) as e:
        print(f"whose: {e}", file=sys.stderr)
        sys.exit(2)
