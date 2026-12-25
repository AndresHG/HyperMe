"""Reads the invented meetings aloud into files and through Apple's recognizer, so that the notes are made from
real mistakes (spec 1293, section 7).
  usage: uv run --with numpy python voices.py say WORK ID...                    the voices, one file a side
         uv run --with numpy python voices.py hear WORK APPLELIVE DB OUT ID...  a room and a murmur DB under the voice; OUT/<ID>.txt

Files only: nothing is played, no microphone, no permission. `Me` has one voice and `Them` others, each side in
its own file with silence while the other talks, as the app records. The words go back to the turn they were said
in, by their time, under the turn's own label, so places/ still serves."""
import json, os, pathlib, subprocess, sys, wave
import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "localmeet"))
from live_bench import errs, norm  # noqa: E402
from notes import load, turns  # noqa: E402

RATE = 16000
VOICES = {"es": ("Mónica", ["Eddy (Español (España))", "Flo (Español (España))", "Reed (Español (España))", "Sandy (Español (España))"]),
          "en": ("Samantha", ["Daniel", "Karen", "Rishi", "Moira"])}


def pcm(path):
    with wave.open(str(path)) as w:
        return np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").astype(np.float32)


def save(path, samples):
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE); w.writeframes(np.clip(samples, -32767, 32767).astype("<i2").tobytes())


def say(work, id):
    k, said = load("keys", f"{id}.json"), turns(id)
    me, them = VOICES[k["lang"]]
    sides, spans, now = {"Me": [], "Them": []}, [], 0
    for n, (_, who, text) in enumerate(said):
        clip = work / f"{id}-turn.wav"
        subprocess.run(["say", "-v", me if who == "Me" else them[n // 2 % len(k["them"]) % len(them)], "-o", str(clip), f"--data-format=LEI16@{RATE}", "--", text], check=True)
        sound = np.concatenate([pcm(clip), np.zeros(RATE // 4)])
        for side in sides:
            sides[side].append(sound if side == who else np.zeros(len(sound)))
        spans.append((now, now + len(sound) / RATE, who))
        now = spans[-1][1]
    clip.unlink()
    for side, parts in sides.items():
        save(work / f"{id}-{side}.wav", np.concatenate(parts))
    (work / f"{id}.json").write_text(json.dumps(spans))
    print(f"{id}: {now / 60:.0f} min of speech", flush=True)


def room(sound, db, seed):
    """An echo of 0.4 s, and behind it a murmur without words: five pieces of the same voices, backwards."""
    rng = np.random.default_rng(seed)
    echo = rng.standard_normal(int(0.4 * RATE)) * np.exp(-np.arange(int(0.4 * RATE)) / (0.4 * RATE / 6.9))
    echo *= 0.5 / np.sqrt(np.sum(echo ** 2)); echo[0] = 1
    size = 1 << (len(sound) + len(echo)).bit_length()
    wet = np.fft.irfft(np.fft.rfft(sound, size) * np.fft.rfft(echo, size), size)[:len(sound)]
    voice = sound[np.abs(sound) > 100]
    murmur = sum(np.roll(np.resize(voice[::-1], len(sound)), int(rng.integers(len(sound)))) for _ in range(5))
    level = lambda s: np.sqrt(np.mean(s ** 2))
    return (wet + murmur * level(voice) / level(murmur) * 10 ** (-db / 20)) * 0.5


def hear(work, live, db, out, id):
    k, said, spans = load("keys", f"{id}.json"), turns(id), json.loads((work / f"{id}.json").read_text())
    got = [""] * len(said)
    for side in ("Me", "Them"):
        path = work / f"{id}-{side}-room.wav"
        save(path, room(pcm(work / f"{id}-{side}.wav"), float(db), sum(map(ord, id + side))))
        if os.environ.get("AAC"):  # bits a second: through the small file the app would keep (spec 6.4)
            small = path.with_suffix(".m4a")
            subprocess.run(["afconvert", "-f", "m4af", "-d", "aac", "-b", os.environ["AAC"], str(path), str(small)], check=True)
            subprocess.run(["afconvert", "-f", "WAVE", "-d", "LEI16@16000", "-c", "1", str(small), str(path)], check=True)
            small.unlink()
        o = subprocess.run([live, "--pace", "0", f"{'es-ES' if k['lang'] == 'es' else 'en-US'}={path}"], capture_output=True, text=True)
        path.unlink()
        if o.returncode:
            sys.exit(f"{id} {side}: {o.stdout[-400:]} {o.stderr[-400:]}")
        mine = [n for n, s in enumerate(spans) if s[2] == side]
        for e in map(json.loads, o.stdout.splitlines()):
            for w, a, b, _ in e["runs"] if e["ev"] == "res" and e["final"] else []:
                mid = (a + b) / 2
                got[min(mine, key=lambda n: max(spans[n][0] - mid, mid - spans[n][1], 0))] += w
    (HERE / out).mkdir(exist_ok=True)
    (HERE / out / f"{id}.txt").write_text("".join(f"[{t}] {who}: {' '.join(g.split())}\n" for (t, who, _), g in zip(said, got) if g.strip()))
    ref, hyp = norm(" ".join(t for _, _, t in said)).split(), norm(" ".join(got)).split()
    print(f"{id} {k['lang']} murmur {db} dB under: {100 * errs(ref, hyp) / len(ref):.1f}% of words wrong, {sum(not g.strip() for g in got)} of {len(got)} turns with no words", flush=True)


if __name__ == "__main__":
    what, work, *rest = sys.argv[1:]
    work = pathlib.Path(work); work.mkdir(parents=True, exist_ok=True)
    if what == "say":
        for i in rest:
            say(work, i)
    else:
        for i in rest[3:]:
            hear(work, *rest[:3], i)
