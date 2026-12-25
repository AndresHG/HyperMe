"""`run.py dry`: the counting and the rule on made-up answers and made-up sound (tones, noise, silence). Needs no download."""
import sys, tempfile
from pathlib import Path
import numpy as np
import run, sound


def same(what, got, want):
    print("ok  " if got == want else "BAD ", what, "" if got == want else f": {got}, not {want}")
    return got == want


def scores(total, **at):
    s = [0.0] * total
    for i, v in at.items():
        s[int(i[1:])] = v
    return {"scores": s}


def counting():
    level = lambda line, got, since=0.0: run.yes("level", line, got, since)
    two = scores(60, p10=7, p29=7)
    yield same("two pieces inside 2 s add up", level((6, .2), two), 3.0)
    yield same("two pieces more than 2 s apart do not", level((6, .2), scores(60, p10=7, p30=7)), None)
    yield same("a piece under the line is nothing", level((9, .2), two), None)
    yield same("four are needed for 0.4 s", level((6, .4), scores(60, p1=6, p2=6, p3=6)), None)
    yield same("what came before the first word does not count", level((6, .2), two, 2.0), None)
    yield same("earshot: ten frames are 0.16 s", run.yes("earshot", (.5, .16), {"scores": [0.0] * 5 + [.5] * 10}), .24)
    yield same("earshot: nine are not", run.yes("earshot", (.5, .16), {"scores": [.5] * 9 + [0.0] * 99}), None)
    windows = {"windows": {"1": [[1.0, .1], [1.5, .5]], "3": [[3.0, .3]]}}
    yield same("classifier: one window of its length", run.yes("classifier", (.4, 1), windows), 1.5)
    yield same("classifier: the other length has its own", run.yes("classifier", (.4, 3), windows), None)
    voice, empty = dict(kind="soft", first=0), dict(kind="empty", first=0)
    yield same("a failure is a voice missed", run.answer("level", (6, .2), voice, None), False)
    yield same("a failure keeps an empty call open", run.answer("level", (6, .2), empty, {"error": "x"}), True)
    yield same("yeses and totals by kind", run.count("level", (6, .2), [voice, voice, empty], [two, None, scores(60)]), {"soft": [1, 2], "empty": [0, 1]})


def rule():
    def tuned(speech, false, empty=0, zeros=0):
        c = {k: [0, 0] for k in run.SPEECH + ("talk",) + run.FALSE}
        return {**c, "soft": [speech, 30], "keys": [false, 20], "empty": [empty, 10], "zeros": [zeros, 5]}
    yield same("tuning: a line that hears zeros, or 2 empty starts, is dropped", run.pick([tuned(30, 0, zeros=1), tuned(30, 0, empty=2), tuned(9, 9, empty=1)]), 2)
    yield same("tuning: no line left", run.pick([tuned(30, 0, zeros=1)]), None)
    yield same("tuning: speech goes before keys and music", run.pick([tuned(29, 0), tuned(30, 20)]), 1)
    yield same("tuning: then the fewest false voices", run.pick([tuned(30, 5), tuned(30, 4)]), 1)
    yield same("tuning: then the one that says yes more easily", run.pick([tuned(30, 4), tuned(30, 4)]), 0)
    cost = dict(first=[2999.0] * 10, core=15, peak=400, before=20, after=30)
    good = dict(soft=[60, 60], far=[60, 60], normal=[39, 40], noise=[39, 40], talk=[10, 10], zeros=[0, 10], empty=[1, 10])
    yield same("limits: at each limit it is in", run.broken(good, cost), [])
    for k, v in dict(soft=[59, 60], far=[59, 60], normal=[38, 40], noise=[38, 40], talk=[9, 10], zeros=[1, 10], empty=[2, 10]).items():
        yield same(f"limits: one more wrong in {k} and it is out", len(run.broken({**good, k: v}, cost)), 1)
    for k, v in dict(first=[100.0] * 9 + [3001.0], core=15.1, peak=401, after=31).items():
        yield same(f"limits: {k} over its limit", len(run.broken(good, {**cost, k: v})), 1)
    yield same("within 4 is a tie, and the first of the order wins", run.best(dict(earshot=14, classifier=10)), "earshot")
    yield same("5 is not", run.best(dict(earshot=15, classifier=10)), "classifier")
    yield same("the level passed: he chooses", "chooses between the careful level (recommended) and classifier" in run.verdict(dict(level=80, earshot=9, classifier=0)), True)
    yield same("nothing passed", "second round" in run.verdict({}), True)


def heard(tmp):
    """Through the two programs and the codec, with known sound: this also answers whether they take 16 kHz and 16 kbps."""
    rng, n = np.random.default_rng(1), 15 * sound.RATE
    tone = np.sin(2 * np.pi * 440 * np.arange(sound.RATE) / sound.RATE)
    hiss = sound.noise(n, -65, rng)
    bed = hiss.copy()
    sound.place(bed, sound.at(tone, -50), 8)
    files = {"zeros": np.zeros(n), "hiss": hiss, "tone": bed}
    files |= {f"{k}, codec": sound.codec(s, tmp) for k, s in list(files.items())}
    for i, s in enumerate(files.values()):
        sound.save(tmp / f"{i}.wav", s)
    paths = [tmp / f"{i}.wav" for i in range(len(files))]
    if not run.RUST.exists() or not run.SWIFT.exists():
        yield same("both programs are built (README.md)", False, True)
        return
    got = {o: dict(zip(files, run.hear(o, paths))) for o in run.ORDER}
    yield same("level: nothing in zeros, nor in hiss", [run.yes("level", (6, .2), got["level"][k]) for k in ("zeros", "hiss", "zeros, codec")], [None] * 3)
    yield same("level: the tone, 0.2 s after it begins", run.yes("level", (12, .2), got["level"]["tone"], 8.0), 8.2)
    yield same("level: and not before", run.yes("level", (6, .2), got["level"]["tone"], 0, 8.0), None)
    yield same("codec: the tone is still there at its second", abs((run.yes("level", (9, .2), got["level"]["tone, codec"]) or 0) - 8.2) <= .11, True)
    yield same("earshot: 937 frames in 15 s", len(got["earshot"]["hiss"]["scores"]), 937)
    ends = {w: v for w, v in got["classifier"]["hiss"].get("windows", {}).items()}
    yield same("classifier: answers at 16 kHz with windows of 1 and 3 s", [bool(ends.get(w)) and abs(ends[w][0][0] - int(w)) < .1 for w in ("1", "3")], [True, True])
    print("     windows end at", {w: [round(t, 2) for t, _ in v[:4]] for w, v in ends.items()})


def main():
    with tempfile.TemporaryDirectory() as tmp:
        bad = [*counting(), *rule(), *heard(Path(tmp))].count(False)
    if bad:
        sys.exit(f"{bad} wrong")
    print("all as expected")
