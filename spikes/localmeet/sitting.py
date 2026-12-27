"""Starts the call test, tells the owner what to do, and measures it from outside. usage: by sitting.sh only.
What it checks by itself: the test program opens no file for writing but its log, and the log holds only levels, counts and times."""
import array, json, os, pathlib, signal, statistics, subprocess, sys, time, wave
from live_bench import ps
from usage import footprint

app, voices, out, how = sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3]), sys.argv[4]
dry = how == "dry"
log = out / f"{how}.jsonl"
log.unlink(missing_ok=True)
SAY = {
    "permissions": "macOS asks two things of \"HyperMe call test\": the microphone, and recording the system's sound. Allow both.",
    "read": "Now read anything aloud for 25 seconds, as you talk in a call. Only how loud it is gets noted.",
    "leave": "Done. You have a minute to leave the room and close the door. You will hear invented voices: that is the test.",
}
OK = {"ev", "t", "pid", "dry", "short", "side", "frames", "loud_db", "middle_db", "part", "label", "n", "none", "median_ms", "p90_ms", "max_ms",
      "in_microphone", "in_system_sound", "what", "why", "name", "at", "code", "microphone", "speakers"}
SERVICE = "localspeechrecognition"


def lines():
    return [json.loads(l) for l in log.read_text().splitlines()] if log.exists() else []


def writing(pid):  # files the program has open for writing, but its log
    r = subprocess.run(["lsof", "-a", "-p", str(pid), "-Fatn"], capture_output=True, text=True).stdout
    found, mode, kind = set(), "", ""
    for l in r.splitlines():
        if l[0] == "f": mode = kind = ""
        elif l[0] == "a": mode = l[1:]
        elif l[0] == "t": kind = l[1:]
        elif l[0] == "n" and kind == "REG" and mode in ("w", "u") and l[1:] != os.path.realpath(log): found.add(l[1:])
    return found


# The voices without their silences, so that every part has somebody speaking.
speech = out / "voices.wav"
with wave.open(voices) as r, wave.open(str(speech), "wb") as w:
    assert r.getparams()[:3] == (1, 2, 16000), "the voices must be 16 kHz, one channel, 16 bits"
    w.setparams(r.getparams())
    while piece := r.readframes(1600):
        if max(map(abs, array.array("h", piece))) > 300: w.writeframes(piece)

args = ["run", "--log", str(log), "--with", str(os.getpid()), "--them", str(speech), "--locale", "es-ES"] + (["--dry", "--short"] if dry else [])
before = {p for p, *_ in ps()}
runner = subprocess.Popen(["caffeinate", "-di", "open", "-n", "-W", app, "--args", *args])
load, wrote, told, pid = [], set(), 0, None


def end(*_):  # the test ends by itself within a second of this program
    print("\nStopped. The microphone closes within a second."); os._exit(1)


for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP): signal.signal(s, end)
print("Starting. Use the Mac's own speakers, no headphones, volume in the middle. Ctrl-C ends it at any moment.", flush=True)
while runner.poll() is None:
    seen = lines()
    for l in seen[told:]:
        if l["ev"] == "begin": pid = l["pid"]
        if l["ev"] == "say": print("\n" + SAY[l["what"]], flush=True)
        if l["ev"] == "part": print(f"  measuring: {l['name']}", flush=True)
    told = len(seen)
    if pid:
        wrote |= writing(pid)
        for p, t, _, c in ps():
            if p == pid or c == SERVICE and p not in before:
                load.append((time.clock_gettime(time.CLOCK_UPTIME_RAW), "test" if p == pid else "Apple's service", p, t, footprint(p)))
    time.sleep(1 if dry else 3)

seen = lines()
strange = {k for l in seen for k in l} - OK
ended = [l for l in seen if l["ev"] in ("end", "stopped")]
report = [f"ended: {ended[-1] if ended else 'without a word'}"]
marks = [(l["t"], l["name"]) for l in seen if l["ev"] == "part"] + [(seen[-1]["t"], None)] if seen else []
for (a, name), (b, _) in zip(marks, marks[1:]):
    for who in ("test", "Apple's service"):
        by = {}
        for t, w, p, cpu, mb in load:
            if w == who and a <= t <= b: by.setdefault(p, []).append((t, cpu, mb))
        by = {p: r for p, r in by.items() if len(r) > 1}
        if by:
            busy = sum((r[-1][1] - r[0][1]) / (r[-1][0] - r[0][0]) for r in by.values())
            mbs = sum(statistics.median([m for *_, m in r if m is not None] or [0]) for r in by.values())
            report.append(f"{name}: {who} {100 * busy:.1f}% of one core, {mbs:.0f} MB")
report += [json.dumps({k: v for k, v in l.items() if k != "t"}) for l in seen if l["ev"] in ("begin", "level", "keys", "words", "error")]
report += [f"files the test had open for writing, but its log: {sorted(wrote) or 'none'}",
           f"sound files in its folder, but the voices it plays: {[str(p) for p in out.rglob('*') if p != speech and p.suffix in ('.wav', '.m4a', '.caf', '.aac', '.raw')] or 'none'}",
           f"anything in the log but levels, counts and times: {sorted(strange) or 'nothing'}"]
(out / f"{how}.txt").write_text("\n".join(report) + "\n")
print("\n" + "\n".join(report))
sys.exit(0 if ended and ended[-1]["ev"] == "end" and not wrote and not strange else 1)
