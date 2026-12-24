"""Reads the invented meetings aloud into files and through Apple's recognizer, so that the notes are made from
real mistakes (spec 1293, section 7).   usage: voices.py APPLELIVE ID...

Files only: nothing is played, no microphone, no permission. `Me` has one voice and `Them` others, each side in
its own file with silence while the other talks, as the app records. The words go back to the turn they were said
in, by their time, under the turn's own label, so places/ still serves. Writes read/<id>.txt and prints words wrong."""
import json, pathlib, subprocess, sys, tempfile, wave

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "localmeet"))
from live_bench import errs, norm  # noqa: E402
from notes import load, turns  # noqa: E402

RATE = 16000
VOICES = {"es": ("Mónica", ["Eddy (Español (España))", "Flo (Español (España))", "Reed (Español (España))", "Sandy (Español (España))"]),
          "en": ("Samantha", ["Daniel", "Karen", "Rishi", "Moira"])}


def spoken(voice, text, path):
    subprocess.run(["say", "-v", voice, "-o", str(path), f"--data-format=LEI16@{RATE}", "--", text], check=True)
    with wave.open(str(path)) as w:
        return w.readframes(w.getnframes())


def read(live, id):
    k, said = load("keys", f"{id}.json"), turns(id)
    me, them = VOICES[k["lang"]]
    sides, spans, now = {"Me": [], "Them": []}, [], 0
    with tempfile.TemporaryDirectory() as d:
        d = pathlib.Path(d)
        for n, (_, who, text) in enumerate(said):
            pcm = spoken(me if who == "Me" else them[n // 2 % len(k["them"]) % len(them)], text, d / "t.wav") + bytes(RATE // 2)  # and a quarter of a second
            for side in sides:
                sides[side].append(pcm if side == who else bytes(len(pcm)))
            spans.append((now, now + len(pcm) / 2 / RATE, who))
            now = spans[-1][1]
        words = {}
        for side, parts in sides.items():
            with wave.open(str(d / f"{side}.wav"), "wb") as w:
                w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE); w.writeframes(b"".join(parts))
            o = subprocess.run([live, "--pace", "0", f"{'es-ES' if k['lang'] == 'es' else 'en-US'}={d / f'{side}.wav'}"], capture_output=True, text=True)
            if o.returncode:
                sys.exit(f"{id} {side}: {o.stdout[-400:]} {o.stderr[-400:]}")
            words[side] = [r for l in o.stdout.splitlines() for e in [json.loads(l)] if e["ev"] == "res" and e["final"] for r in e["runs"]]
    got = [""] * len(said)
    for side, runs in words.items():
        mine = [n for n, s in enumerate(spans) if s[2] == side]
        for w, a, b, _ in runs:
            mid = (a + b) / 2
            got[min(mine, key=lambda n: max(spans[n][0] - mid, mid - spans[n][1], 0))] += w
    (HERE / "read").mkdir(exist_ok=True)
    (HERE / "read" / f"{id}.txt").write_text("".join(f"[{t}] {who}: {' '.join(g.split())}\n" for (t, who, _), g in zip(said, got) if g.strip()))
    ref, hyp = norm(" ".join(t for _, _, t in said)).split(), norm(" ".join(got)).split()
    print(f"{id} {k['lang']}: {now / 60:.0f} min of speech, {100 * errs(ref, hyp) / len(ref):.1f}% of words wrong, {sum(not g.strip() for g in got)} turns with no words", flush=True)


if __name__ == "__main__":
    for i in sys.argv[2:]:
        read(sys.argv[1], i)
