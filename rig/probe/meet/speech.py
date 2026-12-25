"""Spec 1293, slice 0, tasks 0.6 and 0.7, from files only: is AAC at 32 kbps read as well as raw sound,
and what hears that somebody speaks.   usage: speech.py MEET APPLELIVE OUT

Runs on a Mac that has Apple's two models (the hosted ones have none): reads files, plays nothing, asks nothing.

All sound is made here: macOS's voices reading invented text, keys and room noise from random numbers,
chords, and macOS's own singing voices over them, the hardest case. The marks are the spec's, 6.2 and 6.4."""
import array, json, math, os, pathlib, random, subprocess, sys, wave

here = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[2] / "spikes" / "localmeet"))
from live_bench import errs, norm  # noqa: E402

meet, live, out = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3]) / "speech"
texts, RATE = here.parents[2] / "spikes" / "localmeet" / "live", 16000
VOICES = {"es": ["Mónica", "Eddy (Español (España))", "Flo (Español (España))", "Reed (Español (España))"],
          "en": ["Samantha", "Daniel", "Karen", "Rishi"]}
ALONE = bool(os.environ.get("ALONE"))  # the recognizer without the detector
SINGERS = ["Cellos", "Good News", "Organ", "Bells"]
LOCALE = {"es": "es-ES", "en": "en-US"}


def say(voice, text, path):
    r = subprocess.run(["say", "-v", voice, "-o", str(path), f"--data-format=LEI16@{RATE}", text], capture_output=True, text=True)
    return r.returncode == 0 and path.exists() and path.stat().st_size > 5000


def load(path):
    with wave.open(str(path)) as w:
        return [v / 32768 for v in array.array("h", w.readframes(w.getnframes()))]


def save(path, s):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE)
        w.writeframes(array.array("h", (max(-32767, min(32767, int(v * 32767))) for v in s)).tobytes())


def db(s):
    return 10 * math.log10(max(sum(v * v for v in s) / max(len(s), 1), 1e-12))


def at(s, level):
    g = 10 ** ((level - db(s)) / 20)
    return [v * g for v in s]


def formats():
    """0.6: every text by every voice, raw and through AAC. Words wrong against the text that was read."""
    rows, d = [], out / "formats"
    d.mkdir(parents=True, exist_ok=True)
    for lang in ("es", "en"):
        for t in ("a", "b"):
            text = (texts / f"{lang}-{t}.txt").read_text()
            for v, voice in enumerate(VOICES[lang]):
                raw, m4a, back = d / f"{lang}-{t}-{v}.wav", d / f"{lang}-{t}-{v}.m4a", d / f"{lang}-{t}-{v}-aac.wav"
                if not say(voice, text, raw):
                    print(f"- no voice {voice} here"); continue
                subprocess.run(["afconvert", "-f", "m4af", "-d", "aac", "-b", "32000", str(raw), str(m4a)], check=True)
                subprocess.run(["afconvert", "-f", "WAVE", "-d", "LEI16@16000", "-c", "1", str(m4a), str(back)], check=True)
                row = dict(lang=lang, text=t, voice=voice, bytes=[raw.stat().st_size, m4a.stat().st_size])
                for name, f in (("raw", raw), ("aac", back)):
                    o = subprocess.run([live, "--pace", "0", f"{LOCALE[lang]}={f}"], capture_output=True, text=True)
                    ev = [json.loads(l) for l in o.stdout.splitlines()]
                    said = norm(" ".join(e["text"] for e in ev if e["ev"] == "res" and e["final"])).split()
                    ref = norm(text).split()
                    row[name] = 100 * errs(ref, said) / len(ref)
                    if o.returncode:
                        row["error"] = o.stdout[-300:]
                rows.append(row)
    (d / "rows.json").write_text(json.dumps(rows, ensure_ascii=False, indent=1))
    print("## Raw sound and AAC at 32 kbps, words wrong\n\n| Text | Voice | Raw | AAC | Difference | Size of AAC |\n| --- | --- | --- | --- | --- | --- |")
    for r in rows:
        print(f"| {r['lang']} {r['text']} | {r['voice']} | {r['raw']:.1f}% | {r['aac']:.1f}% | {r['aac'] - r['raw']:+.1f} | {100 * r['bytes'][1] / r['bytes'][0]:.0f}% |{r.get('error', '')}")
    for lang in ("es", "en"):
        q = [r["aac"] - r["raw"] for r in rows if r["lang"] == lang]
        if q:
            print(f"\n{lang}: mean difference {sum(q) / len(q):+.2f} points, worst {max(q):+.1f}. Mark: at most +1.")


def clips():
    """40 of each kind, 10 s, at the levels a quiet or a near voice has. Room noise under all of them."""
    rng, d, made = random.Random(int(os.environ.get("SEED", "1293"))), out / "clips", []
    d.mkdir(parents=True, exist_ok=True)
    n = RATE * 10
    room = lambda: at([rng.gauss(0, 1) for _ in range(n)], rng.uniform(-68, -55))
    add = lambda a, b: [x + y for x, y in zip(a, b)]

    def keys(level):
        s = [0.0] * n
        i = rng.randint(0, 4000)
        while i < n - 900:
            loud = rng.uniform(.3, 1)
            for j in range(800):
                s[i + j] += loud * rng.gauss(0, 1) * math.exp(-j / 90)
            i += int(rng.choice([.09, .12, .16, .25, .9]) * RATE * rng.uniform(.8, 1.3))
        return at(s, level)

    def chords(level):
        s, i = [0.0] * n, 0
        while i < n:
            notes = [rng.choice([110, 131, 147, 165, 196]) * m for m in (1, 1.25, 1.5, 2)]
            step = int(RATE * rng.choice([.25, .5, 1]))
            for j in range(min(step, n - i)):
                e = math.exp(-j / (RATE * .5))
                s[i + j] = e * sum(math.sin(2 * math.pi * f * h * j / RATE) / h for f in notes for h in (1, 2, 3)) + (rng.gauss(0, 2) * math.exp(-j / 300))
            i += step
        return at(s, level)

    lines = {l: [p for t in ("a", "b") for p in (texts / f"{l}-{t}.txt").read_text().split("\n") if len(p.split()) > 15] for l in ("es", "en")}
    for k in range(40):
        lang = ("es", "en")[k % 2]
        voice, line = VOICES[lang][k // 2 % 4], lines[lang][k // 2 % len(lines[lang])]
        tmp = d / "voice.wav"
        if say(voice, line, tmp):
            v = load(tmp)[:n]
            s = add(at(v, rng.uniform(-42, -20)) + [0.0] * (n - len(v)), room())
            save(d / f"speech-{k:02}-{lang}.wav", add(s, keys(-45)) if k % 4 == 3 else s)
        save(d / f"quiet-{k:02}-{lang}.wav", add(room(), keys(rng.uniform(-50, -25))) if k % 4 else room())
        song = chords(rng.uniform(-35, -15))
        tmp.unlink(missing_ok=True)
        if k % 4 == 0 and say(SINGERS[k // 4 % 4], " ".join(line.split()[:14]), tmp):
            v = load(tmp)[:n]
            song = add(at(v, db(song) + 3) + [0.0] * (n - len(v)), song)
            save(d / f"music-{k:02}-{lang}-sung.wav", add(song, room()))
        else:
            save(d / f"music-{k:02}-{lang}.wav", add(song, room()))
    tmp.unlink(missing_ok=True)
    # Harder speech, when the invented meetings' voices are here (voices.py): 10 s of one side with an echo and a murmur.
    if os.environ.get("MEETINGS"):
        import numpy as np
        sys.path.insert(0, str(here.parents[2] / "spikes" / "meet-notes"))
        from voices import room as murmur
        for k in range(40):
            lang, work = ("es", "en")[k % 2], pathlib.Path(os.environ["MEETINGS"])
            id = {"es": ["T1", "T2", "T3", "T4"], "en": ["T5", "T6", "T7", "T8"]}[lang][k // 2 % 4]
            a, b, who = rng.choice([t for t in json.loads((work / f"{id}.json").read_text()) if t[1] - t[0] > 6])
            with wave.open(str(work / f"{id}-{who}.wav")) as w:
                w.setpos(int(a * RATE)); s = np.frombuffer(w.readframes(n), np.int16).astype(np.float64)
            save(d / f"hard-{k:02}-{lang}.wav", (murmur(s, {"es": 11, "en": 6}[lang], k) / 32768).tolist())
    return sorted(d.glob("*.wav"))


def hearing():
    files, got = clips(), []
    for lang in ("es", "en"):
        o = subprocess.run([meet, "hear", LOCALE[lang], "--secs", "900", *(["--alone"] if ALONE else []), *[str(f) for f in files if f"-{lang}" in f.stem]], capture_output=True, text=True)
        got += [json.loads(l) for l in o.stdout.splitlines()]
    (out / "heard.jsonl").write_text("\n".join(json.dumps(g) for g in got))
    kind = lambda f: pathlib.Path(f).stem.split("-")[0]
    total = {k: sum(kind(f) == k for f in files) for k in ("speech", "hard", "quiet", "music")}
    # The level, in plain code: how many tenths of a second are over a line, and how much they go up and down.
    share = {}
    for f in files:
        s = load(f)
        share[str(f)] = [db(s[i:i + RATE // 10]) for i in range(0, len(s), RATE // 10)]
    print(f"\n## What hears that somebody speaks\n\nClips: {total}. Marks: speech heard in 39 of 40; quiet and music taken for speech in at most 2 of 40 each.\n")
    print("| Way | Speech heard | Speech with an echo and a murmur | Quiet with keys taken for speech | Music taken for speech | Of it, sung |\n| --- | --- | --- | --- | --- | --- |")

    def row(name, hears):
        c = {k: sum(hears(str(f)) for f in files if kind(f) == k) for k in total}
        sung = [f for f in files if "sung" in f.stem]
        print(f"| {name} | {c['speech']} of {total['speech']} | {c['hard']} of {total['hard']} | {c['quiet']} of {total['quiet']} | {c['music']} of {total['music']} | {sum(hears(str(f)) for f in sung)} of {len(sung)} |")

    for line in (-50, -45, -40, -35):
        for need in (10, 30):
            row(f"Level over {line} dB for {need / 10:.0f} s of 10", lambda f: sum(v > line for v in share[f]) >= need)
    for level in (1,) if ALONE else (0, 1, 2):
        by = {g["file"]: g for g in got if g["ev"] == "heard" and g["level"] == level}
        name = f"Apple's detector, level {level}"
        for need in () if ALONE else (.5, 2):
            row(f"{name}, {need} s or more", lambda f: by.get(f, {}).get("speech_secs", 0) >= need)
        if level == 1:
            for need in (1, 3):
                row(f"Apple's recognizer, {need} words or more", lambda f: by.get(f, {}).get("words", 0) >= need)
            for sure in (.5, .6, .7, .8):
                row(f"Recognizer, 3 words or more, confidence {sure}", lambda f: by.get(f, {}).get("words", 0) >= 3 and by[f]["confidence"] >= sure)
    # With the detector beside it, the recognizer refuses a file that has no speech: an answer, not a fault.
    wanted = (1 if ALONE else 3) * len(files)
    errors = [g for g in got if g["ev"] == "error" and "RecogRejected" not in g["msg"]]
    heard = sum(g["ev"] == "heard" or "RecogRejected" in g.get("msg", "") for g in got)
    print(f"\nApple's side read {heard} of {wanted}{'' if heard == wanted else ': ITS ROWS ABOVE ARE NOT AN ANSWER'}.")
    print(f"\nErrors: {len(errors)} {errors[:2]}")


hearing() if os.environ.get("ONLY") == "hearing" else (formats(), hearing())
