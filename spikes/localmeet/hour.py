"""Hours of a call from files, both sides at once, with the fast option: does memory grow, and what does it cost?
  usage: hour.py APPLELIVE OUT LOCALE HOURS PACE ME.wav THEM.wav [--renew SECS]     no microphone, no sound played, no permission
PACE 1 is real speed. The files are repeated until HOURS are full. Two readings of memory for each process: the footprint
(what macOS charges to it, compressed memory included, as the project's budgets count) and what it has in RAM, which also
counts the model files macOS maps in and drops as it likes. aned belongs to the system: only the second can be read."""
import ctypes, json, pathlib, statistics, subprocess, sys, time, wave
from live_bench import ps

live, out, locale, hours, pace, *sides = sys.argv[1:]
more = sides[2:]
out, hours, pace = pathlib.Path(out), float(hours), float(pace)
out.mkdir(parents=True, exist_ok=True)
for name, f in zip(("me", "them"), sides[:2]):
    with wave.open(f) as r, wave.open(str(out / f"{name}.wav"), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
        left = int(hours * 3600 * 16000)
        while left > 0:
            r.rewind()
            left -= min(left, r.getnframes())
            w.writeframes(r.readframes(r.getnframes()))


class Usage(ctypes.Structure):  # rusage_info_v0, <sys/resource.h>
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [(n, ctypes.c_uint64) for n in
                ("user", "system", "idle_wakeups", "interrupt_wakeups", "pageins", "wired", "resident", "footprint", "start", "exit")]


libproc = ctypes.CDLL("/usr/lib/libproc.dylib")


def footprint(pid):
    u = Usage()
    return round(u.footprint / 2 ** 20, 1) if libproc.proc_pid_rusage(pid, 0, ctypes.byref(u)) == 0 else None


OURS = ("applelive", "localspeechrecognition", "aned")
before = {p: t for p, t, _, c in ps() if c in OURS}
start = time.time()
run = subprocess.Popen(["caffeinate", "-i", live, "--fast", "--pace", str(pace), "--limit", str(hours * 3600), *more, *[f"{locale}={out / n}.wav" for n in ("me", "them")]], stdout=open(out / "words.jsonl", "w"))
with open(out / "load.jsonl", "w") as log:
    while run.poll() is None:
        row = {f"{c} {p}": [round(t - before.get(p, 0), 2), round(m, 1), footprint(p)]
               for p, t, m, c in ps() if c == "aned" or c in OURS and p not in before}
        log.write(json.dumps({"at": round((time.time() - start) * pace), **row}) + "\n"); log.flush()
        time.sleep(10 if pace == 1 else 5)
rows = [json.loads(l) for l in open(out / "load.jsonl")]
mine = set.intersection(*[set(r) for r in rows[6:-2]]) - {"at"}  # other readings come and go; ours is there all the time
for c in sorted(mine):
    for k, what in ((2, "footprint"), (1, "in RAM")):
        pieces = [[r[c][k] for r in rows if c in r and r[c][k] is not None and i * 600 <= r["at"] < i * 600 + 600] for i in range(int(hours * 6))]
        print(c, what, "MB, middle of each 10 minutes:", [round(statistics.median(p)) for p in pieces if p])
print("exit", run.returncode, "after", round(time.time() - start), "s")
