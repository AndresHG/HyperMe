"""`run.py dry`: the counting and the rule on made-up answers and made-up sound (tones, noise, silence,
one sentence by the Mac's voice, written to a file and never played). Needs no download."""
import json, sys, tempfile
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
    yield same("a failure is a voice missed", run.answer("level", (6, .2), voice, {"error": "x"}), False)
    yield same("a failure keeps an empty call open", run.answer("level", (6, .2), empty, {"error": "x"}), True)
    yield same("yeses and totals by kind", run.count("level", (6, .2), [voice, voice, empty], [two, {"error": "x"}, scores(60)]), {"soft": [1, 2], "empty": [0, 1]})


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
    call = lambda **k: {**dict(core=15, peak=400, ten=64, after=64, aned=15), **k}
    yield same("three calls: at each limit it is in", run.held([call()] * 3, 54, 5), [])
    yield same("three calls: one over in each and it says so", len(run.held([call(core=16), call(ten=65, after=65), call(peak=401, aned=16)], 54, 5)), 5)
    yield same("limits: at each limit it is in", run.broken(good, cost), [])
    for k, v in dict(soft=[59, 60], far=[59, 60], normal=[38, 40], noise=[38, 40], talk=[9, 10], zeros=[1, 10], empty=[2, 10]).items():
        yield same(f"limits: one more wrong in {k} and it is out", len(run.broken({**good, k: v}, cost)), 1)
    for k, v in dict(first=[100.0] * 9 + [3001.0], core=15.1, peak=401, after=31).items():
        yield same(f"limits: {k} over its limit", len(run.broken(good, {**cost, k: v})), 1)
    yield same("within 4 is a tie, and the first of the order wins", run.best(dict(earshot=14, classifier=10)), "earshot")
    yield same("5 is not", run.best(dict(earshot=15, classifier=10)), "classifier")
    yield same("the level passed: he chooses", "chooses between the careful level (recommended) and classifier" in run.verdict(dict(level=80, earshot=9, classifier=0)), True)
    yield same("nothing passed", "second round" in run.verdict({}), True)


def stops(what, *args):
    try:
        what(*args)
    except SystemExit:
        return True
    return False


def sets():
    """What `make` builds: a far voice in its own room, and nothing in both sets."""
    v, n = sound.Voices.__new__(sound.Voices), 1000
    v.rng, v.turn, v.home = np.random.default_rng(1), {}, {"a": "M1", "b": "M2", "c": "M1"}
    v.rooms = {"M1": [np.full(n, .1)], "M2": [np.full(n, .2)]}  # each room known by its value
    v.sound = {f"{m}.Array1-01": np.zeros(9 * sound.RATE) for m in v.rooms}
    v.lists = {("en", "short"): {a: [(m, 1, 2)] * 4 for a, m in v.home.items()}}
    got = [v.distant("en", True, n) for _ in range(6)]
    yield same("make: each far voice has the room of its own meeting", [(who, float(bed[0]), m) for _, who, bed, m in got],
               [("a", .1, "M1"), ("b", .2, "M2"), ("c", .1, "M1")] * 2)
    yield same("make: the voices of a start are of one meeting", {v.distant("en", True, 1, "M1")[1] for _ in range(4)}, {"a", "c"})
    clip = lambda who, bed="M1", homes=("M1",): dict(kind="far", lang="en", file="x", who=who, bed=bed, homes=list(homes))
    start = lambda homes: {**clip("a,c", homes=homes), "kind": "talk", "away": True}
    yield same("make: good sets pass", sound.wrong([clip("d")], [clip("b"), start(["M1", "M1"])]), [])
    yield same("make: the room of another meeting stops it", len(sound.wrong([clip("a", "M2")], [])), 1)
    yield same("make: a start of two meetings stops it", len(sound.wrong([], [start(["M1", "M2"])])), 1)
    yield same("make: a person in both sets stops it", sound.wrong([clip("c")], [start(["M1"])]), ["in both sets: c"])
    mac = dict(kind="normal", lang="es", who="Mónica")
    yield same("make: one of the Mac's voices in both stops it", sound.wrong([mac], [mac]), ["in both sets: Mónica"])
    lists = {k: {w for l in s["voices"].values() for w in l} | set(s["singers"]) | set(sound.SPEAKERS[k]) | set(s["meetings"]) for k, s in sound.SETS.items()}
    yield same("the lists of the two sets share nobody", lists["tune"] & lists["judge"], set())


def deaths(tmp):
    """A program that dies halfway, or leaves a file out, stops the run and nothing is written."""
    real, items = run.tool, [dict(kind="soft", first=0, file=f"{n}.wav") for n in range(2)]
    one = """print('{"n":0,"scores":[]}')"""
    for which in ("tune", "judge"):
        (tmp / f"{which}.json").write_text(json.dumps(dict(items=items)))
    try:
        for name, script in (("dies halfway", one + "; raise SystemExit(3)"), ("leaves a file out", one)):
            run.tool = lambda *_, **__: [sys.executable, "-c", script]
            yield same(f"tune: a program that {name} stops it, no lines written", (stops(run.tune, tmp), (tmp / "lines.json").exists()), (True, False))
            for f in ("lines", "costs"):
                (tmp / f"{f}.json").write_text("{}")
            yield same(f"judge: a program that {name} stops it, nothing kept", (stops(run.judge, tmp), (tmp / "judged.json").exists()), (True, False))
            (tmp / "lines.json").unlink()
        run.tool = lambda *_, **__: [sys.executable, "-c", one + """; print('{"n":1,"error":"x"}')"""]
        yield same("an error told for one file is an answer", ["error" in g for g in run.hear("level", [0, 1])], [False, True])
    finally:
        run.tool = real


def heard(tmp):
    """Through the two programs and the codec, with known sound: this also answers whether they take 16 kHz and 16 kbps."""
    rng, n = np.random.default_rng(1), 15 * sound.RATE
    tone = np.sin(2 * np.pi * 440 * np.arange(sound.RATE) / sound.RATE)
    hiss = sound.noise(n, -65, rng)
    bed = hiss.copy()
    sound.place(bed, sound.at(tone, -50), 8)
    mono = np.sin(np.arange(sound.RATE) / 20).astype(np.float32) / 2
    sound.save(tmp / "mono.wav", mono)
    yield same("a file that is mono already is read as it is", bool(abs(sound.read(tmp / "mono.wav", tmp) - mono).max() < 1e-3), True)
    voice = sound.say("Mónica", "Buenos días a todos, hoy quiero repasar el estado de la página.", tmp)
    talk, began = hiss.copy(), 8 * sound.RATE
    sound.place(talk, sound.at(voice, -50), 8)
    files = {"zeros": np.zeros(n), "hiss": hiss, "tone": bed, "voice": talk}
    files |= {f"{k}, codec": sound.codec(s, tmp) for k, s in list(files.items())}
    for i, s in enumerate(files.values()):
        sound.save(tmp / f"{i}.wav", s)
    back = sound.load(tmp / f"{list(files).index('voice')}.wav")  # measured in the file, not in what was meant
    level = 10 * np.log10(10 ** (sound.db(back[began:began + len(voice)]) / 10) - 10 ** -6.5)
    yield same("a voice of -50 dB over a hiss of -65 measures so", bool(abs(level + 50) < .5), True)
    n20 = sound.RATE // 50
    begins = next((k * .02 for k in range(len(back) // n20) if sound.db(back[k * n20:(k + 1) * n20]) > -58), 0)
    first = 8 + sound.LEAD
    yield same("and its first word is where the list says, within 0.2 s", first - .021 <= begins <= first + .2, True)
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
    for o in ("earshot", "classifier"):
        yield same(f"{o}: hears that voice at its easiest line", run.yes(o, run.LINES[o][0], got[o]["voice"], first) is not None, True)
    ends = {w: v for w, v in got["classifier"]["hiss"].get("windows", {}).items()}
    yield same("classifier: answers at 16 kHz with windows of 1 and 3 s", [bool(ends.get(w)) and abs(ends[w][0][0] - int(w)) < .1 for w in ("1", "3")], [True, True])
    print("     windows end at", {w: [round(t, 2) for t, _ in v[:4]] for w, v in ends.items()})


def main():
    with tempfile.TemporaryDirectory() as tmp:
        bad = [*counting(), *rule(), *sets(), *deaths(Path(tmp)), *heard(Path(tmp))].count(False)
    if bad:
        sys.exit(f"{bad} wrong")
    print("all as expected")
