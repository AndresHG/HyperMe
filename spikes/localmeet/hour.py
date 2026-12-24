"""An hour of a call from files, at real speed, both sides at once, with the fast option: does memory grow, and what does it cost?
  usage: hour.py APPLELIVE OUT LOCALE ME.wav,ME2.wav THEM.wav,THEM2.wav     no microphone, no sound played, no permission"""
import json, pathlib, subprocess, sys, time, wave
from live_bench import ps

live, out, locale, *sides = sys.argv[1:]
out = pathlib.Path(out); out.mkdir(parents=True, exist_ok=True)
for name, files in zip(("me", "them"), sides):
    with wave.open(str(out / f"{name}.wav"), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
        for f in files.split(","):
            with wave.open(f) as r:
                w.writeframes(r.readframes(r.getnframes()))
OURS = ("applelive", "localspeechrecognition", "aned")
before = {p: t for p, t, _, c in ps() if c in OURS}
start = time.time()
run = subprocess.Popen(["caffeinate", "-i", live, "--fast", "--limit", "3600", *[f"{locale}={out / n}.wav" for n in ("me", "them")]], stdout=open(out / "words.jsonl", "w"))
with open(out / "load.jsonl", "w") as log:
    while run.poll() is None:
        row = {}
        for p, t, m, c in ps():
            if c == "aned" or c in OURS and p not in before:
                row[f"{c} {p}"] = [t - before.get(p, 0), m]
        log.write(json.dumps({"at": round(time.time() - start), **row}) + "\n"); log.flush()
        time.sleep(10)
rows = [json.loads(l) for l in open(out / "load.jsonl")]
mine = set.intersection(*[set(r) for r in rows if 60 < r["at"] < 3500])  # other readings come and go; ours is there all the time
for want in (300, 900, 1800, 2700, 3590):
    r = min(rows, key=lambda r: abs(r["at"] - want))
    print(f"minute {r['at'] / 60:.0f}: " + "; ".join(f"{c} {r[c][0]:.0f} s of processor, {r[c][1]:.0f} MB" for c in sorted(mine - {"at"}) if c in r))
print("exit", run.returncode, "after", round(time.time() - start), "s")
