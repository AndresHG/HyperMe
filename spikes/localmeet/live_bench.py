"""T-1: can several of Apple's recognizers run at once, live? Drives apple/applelive on made-up speech.

usage: live_bench.py clips | run ROUNDS [CASE...] | english | table | language
LIVE_OUT names another folder under out/ for the logs, so a new session does not overwrite an old one.
Standard library only. Files in, numbers out: no microphone, no system audio, no permission. Only `english`
may download (Apple's English model, through macOS): it needs the owner's yes.
"""
import bisect, json, os, random, statistics as st, subprocess, sys, threading, time, wave
from pathlib import Path
from textnorm import norm

B = Path(__file__).parent
C, R = B / "out" / "clips", B / "out" / os.environ.get("LIVE_OUT", "live")
RATE = 16000
VOICES = {"es1": "Mónica", "es2": "Eddy (Español (España))", "en1": "Samantha", "en2": "Daniel"}


def paras(t):
    return (B / "live" / f"{t}.txt").read_text().split("\n")[:-1]


def say(voice, text, out):
    if not out.exists():
        subprocess.run(["say", "-v", VOICES[voice], "-o", str(out), f"--data-format=LEI16@{RATE}", text], check=True)
    with wave.open(str(out)) as w:
        return w.readframes(w.getnframes())


def save(name, pcm):
    with wave.open(str(C / f"{name}.wav"), "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(RATE); w.writeframes(pcm)


def clips():
    """X.wav: one text without a break. turns-X: two people taking turns, each silent (zeros) while the other talks."""
    (C / "p").mkdir(parents=True, exist_ok=True)
    gap = bytes(RATE)  # half a second
    for t, v in [("es-a", "es1"), ("es-b", "es2"), ("es-a", "es2"), ("es-b", "es1"), ("en-a", "en1"), ("en-b", "en2")]:
        save(f"{t}-{v}", b"".join(say(v, p, C / "p" / f"{t}-{v}-{i}.wav") + gap for i, p in enumerate(paras(t))))
    for name, (a, va), (b, vb) in [("es", ("es-a", "es1"), ("es-b", "es2")), ("mix", ("es-a", "es1"), ("en-b", "en2"))]:
        ta = tb = b""
        for i, (pa, pb) in enumerate(zip(paras(a), paras(b))):
            x, y = say(va, pa, C / "p" / f"{a}-{va}-{i}.wav") + gap, say(vb, pb, C / "p" / f"{b}-{vb}-{i}.wav") + gap
            ta += x + bytes(len(y)); tb += bytes(len(x)) + y
        save(f"turns-{name}-me", ta); save(f"turns-{name}-them", tb)
        if name == "es":
            save("soak-me", ta * 8); save("soak-them", tb * 8)


ES, EN = "es-ES", "en-US"
A, D, A2, D2 = "es-a-es1", "es-b-es2", "es-b-es1", "es-a-es2"
CASES = {  # name: (options, [(locale, clip)])
    "1 es (first)": ([], [(ES, A)]), "1 es (second)": ([], [(ES, D)]),
    "2 es+es": ([], [(ES, A), (ES, D)]),
    "1 es (first), fast": (["--fast"], [(ES, A)]), "1 es (second), fast": (["--fast"], [(ES, D)]),
    "2 es+es, fast": (["--fast"], [(ES, A), (ES, D)]),
    "2 es+es, fast, settle 5": (["--fast", "--settle", "5"], [(ES, A), (ES, D)]),
    "2 turns, fast, settle 5": (["--fast", "--settle", "5"], [(ES, "turns-es-me"), (ES, "turns-es-them")]),
    "3 es+es+es, fast": (["--fast"], [(ES, A), (ES, D), (ES, A2)]),
    "1 turns me, fast": (["--fast"], [(ES, "turns-es-me")]), "1 turns them, fast": (["--fast"], [(ES, "turns-es-them")]),
    "2 turns, fast": (["--fast"], [(ES, "turns-es-me"), (ES, "turns-es-them")]),
    "soak, fast": (["--fast"], [(ES, "soak-me"), (ES, "soak-them")]),
    "after, one": (["--pace", "0"], [(ES, "soak-me")]), "after, two": (["--pace", "0"], [(ES, "soak-me"), (ES, "soak-them")]),
    "12 es, fast": (["--fast", "--limit", "40"], [(ES, A), (ES, D)] * 6),
    "16 es, fast": (["--fast", "--limit", "40"], [(ES, A), (ES, D)] * 8),
    "24 es, fast": (["--fast", "--limit", "40"], [(ES, A), (ES, D)] * 12),
    # English, only where its model is installed
    "1 en, fast": (["--fast"], [(EN, "en-b-en2")]), "1 en (first), fast": (["--fast"], [(EN, "en-a-en1")]),
    "2 es+en, fast": (["--fast"], [(ES, A), (EN, "en-b-en2")]),
    "3 es+en+es, fast": (["--fast"], [(ES, A), (EN, "en-b-en2"), (ES, D)]),
    "1 en": ([], [(EN, "en-b-en2")]), "1 en (first)": ([], [(EN, "en-a-en1")]), "2 es+en": ([], [(ES, A), (EN, "en-b-en2")]),
    "2 en+en, fast": (["--fast"], [(EN, "en-a-en1"), (EN, "en-b-en2")]),
    "2 turns es+en, fast": (["--fast"], [(ES, "turns-mix-me"), (EN, "turns-mix-them")]),
    "24 es+en, fast": (["--fast", "--limit", "40"], [(ES, A), (EN, "en-b-en2")] * 12),
    "after, es+en": (["--pace", "0"], [(ES, "turns-mix-me"), (EN, "turns-mix-them")]),
    "both on es, fast": (["--fast"], [(ES + "+" + EN, A)]), "both on en, fast": (["--fast"], [(EN + "+" + ES, "en-b-en2")]),
}
ENGLISH = [c for c in CASES if any(EN in l for l, _ in CASES[c][1])]
MAIN = [c for c in CASES if c.split()[0] in ("1", "2", "3") and c not in ENGLISH]


def ref(clip):
    if clip.startswith("turns-es") or clip.startswith("soak"):
        return norm(" ".join(paras("es-a" if clip.endswith("me") else "es-b"))) .split() * (8 if clip.startswith("soak") else 1)
    if clip.startswith("turns-mix"):
        clip = "es-a" if clip.endswith("me") else "en-b"
    return norm(" ".join(paras(clip[:4]))).split()


def errs(r, h):
    """Word edits between two lists (Levenshtein, one row)."""
    row = list(range(len(h) + 1))
    for i, x in enumerate(r, 1):
        prev, row[0] = row[0], i
        for j, y in enumerate(h, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (x != y))
    return row[-1]


def cputime(s):
    p = s.replace("-", ":").split(":")
    return sum(float(x) * m for x, m in zip(reversed(p), (1, 60, 3600, 86400)))


def ps():
    out = subprocess.run(["ps", "-Ao", "pid=,time=,rss=,comm="], capture_output=True, text=True).stdout
    for l in out.splitlines():
        pid, t, rss, comm = l.split(None, 3)
        yield int(pid), cputime(t), int(rss) / 1024, comm.rsplit("/", 1)[-1]


def run(name, k):
    opts, streams = CASES[name]
    before = {p: t for p, t, _, c in ps() if c in ("localspeechrecognition", "aned")}
    seen, load, busy, stop = {}, [], [], threading.Event()

    def watch():
        while not stop.is_set():
            rust = 0
            mem = {}
            for p, t, m, c in ps():
                rust += c == "rustc"
                if c == "applelive" or c == "aned" or (c == "localspeechrecognition" and p not in before):
                    seen[p] = (c, max(t - before.get(p, 0), 0)); mem[c] = mem.get(c, 0) + m
            for c, m in mem.items():
                peak[c] = max(peak.get(c, 0), m)
            load.append(os.getloadavg()[0]); busy.append(rust)
            stop.wait(0.5)
    peak = {}
    th = threading.Thread(target=watch); th.start()
    w0 = time.time()
    r = subprocess.run(["caffeinate", "-i", str(B / "apple/applelive"), *opts, *[f"{l}={C / c}.wav" for l, c in streams]],
                       capture_output=True, text=True)
    wall = time.time() - w0
    stop.set(); th.join()
    cpu = {}
    for c, t in seen.values():
        cpu[c] = cpu.get(c, 0) + t
    head = dict(ev="run", case=name, k=k, exit=r.returncode, wall=wall, cpu=cpu, peak_mb=peak, when=time.strftime("%H:%M"),
                load=[min(load), st.mean(load), max(load)], rustc=st.mean(busy), stderr=r.stderr[-300:])
    (R / f"{name.replace(' ', '_')}-{k}.jsonl").write_text(json.dumps(head) + "\n" + r.stdout)
    print(time.strftime("%H:%M"), name, k, "exit", r.returncode, "load %.1f" % st.mean(load), flush=True)


def pct(v, q):
    v = sorted(v)
    return v[min(len(v) - 1, int(q * len(v)))] if v else float("nan")


def measure(path):
    ev = [json.loads(l) for l in open(path)]
    head, ev = ev[0], ev[1:]
    streams, rows = CASES[head["case"]][1], []
    for i, (loc, clip) in enumerate(streams):
        for l in loc.split("+"):
            res = [e for e in ev if e["ev"] == "res" and e["s"] == i and e["loc"] == l]
            fin = [e for e in res if e["final"]]
            words = [(norm(w), a, b, e["t"]) for e in fin for w, a, b, _ in e["runs"] if norm(w)]
            conf = [c for e in fin for *_, c in e["runs"] if c >= 0]
            hyp = norm(" ".join(e["text"] for e in fin)).split()
            r = ref(clip)
            if "--limit" in CASES[head["case"]][0]:
                r = r[:0]
            grey, white = [], []
            if CASES[head["case"]][0][:1] != ["--pace"]:  # delays mean nothing when the file is not fed at real speed
                times, counts, starts = [e["t"] for e in res], [len(norm(e["text"]).split()) for e in res], [w[1] for w in words]
                for n, (w, a, b, tf) in enumerate(words):
                    white.append(tf - b)
                    # first result, grey or white, that already holds this word: as many words as from its start to here
                    for k in range(bisect.bisect_left(times, a), len(res)):
                        e = res[k]
                        if e["a"] <= a + 0.05 and e["b"] >= a and counts[k] >= n + 1 - bisect.bisect_left(starts, e["a"] - 0.05):
                            grey.append(e["t"] - b); break
            t = sorted(e["t"] for e in res)
            rows.append(dict(s=i, loc=l, clip=clip, results=len(res), words=len(hyp),
                             wer=errs(r, hyp) / len(r) if r else None, conf=st.mean(conf) if conf else None,
                             grey50=pct(grey, .5), grey95=pct(grey, .95), white50=pct(white, .5), white95=pct(white, .95),
                             first=t[0] if t else None, last=t[-1] if t else None,
                             gap=max((y - x for x, y in zip(t, t[1:])), default=None),
                             done=[e["t"] for e in ev if e["ev"] == "done" and e["s"] == i],
                             late=[e["feed_late_max"] for e in ev if e["ev"] == "done" and e["s"] == i],
                             secs=[e["secs"] for e in ev if e["ev"] == "ready" and e["s"] == i],
                             errors=[(e["at"], e["msg"][:120], e.get("ns")) for e in ev if e["ev"] == "error" and e["s"] in (i, -1)],
                             text=" ".join(hyp)))
    return head, rows


def table():
    for name in CASES:
        got = [measure(p) for p in sorted(R.glob(f"{name.replace(' ', '_')}-*.jsonl"))]
        if not got:
            continue
        h = [g[0] for g in got]
        secs = max(r["secs"][0] for r in got[0][1])
        f = lambda v, s="%.1f": " ".join(s % x if x is not None and x == x else "-" for x in v)
        print(f"\n## {name}: {len(got)} runs at {', '.join(x['when'] for x in h)}, audio {secs:.0f} s, load {f([x['load'][1] for x in h])}, "
              f"rustc {f([x['rustc'] for x in h])}, exit {[x['exit'] for x in h]}")
        for c in ("applelive", "localspeechrecognition", "aned"):
            print(f"  {c}: % of one core {f([100 * x['cpu'].get(c, 0) / x['wall'] for x in h])}; cpu s {f([x['cpu'].get(c, 0) for x in h])}; "
                  f"peak MB {f([x['peak_mb'].get(c, 0) for x in h], '%.0f')}")
        for j in range(len(got[0][1])):
            q = [g[1][j] for g in got if len(g[1]) > j]
            print(f"  [{q[0]['s']} {q[0]['loc']} {q[0]['clip']}] WER% {f([100 * x['wer'] if x['wer'] is not None else None for x in q])} | results {[x['results'] for x in q]} "
                  f"| same text every run {len({x['text'] for x in q}) == 1} | conf {f([x['conf'] for x in q], '%.2f')} | grey p50 {f([x['grey50'] for x in q])} p95 {f([x['grey95'] for x in q])} "
                  f"| white p50 {f([x['white50'] for x in q])} p95 {f([x['white95'] for x in q])} | first {f([x['first'] for x in q])} | longest gap {f([x['gap'] for x in q])} "
                  f"| end {f([x['done'][0] - x['secs'][0] if x['done'] else None for x in q], '%.2f')} | fed late {f([1000 * x['late'][0] if x['late'] else None for x in q], '%.0f')} ms | errors {[x['errors'] for x in q if x['errors']]}")


LANG_VOICES = {"es": ["Mónica", "Eddy (Español (España))", "Flo (Español (España))", "Paulina"],
               "en": ["Samantha", "Daniel", "Karen", "Rishi"]}


def language():
    """Which language is it? Reads the start of each clip in Spanish and in English, as after a call, and compares.
    Guess: the language whose words have the higher mean confidence. The words read are also counted."""
    d = B / "out" / "language"; d.mkdir(exist_ok=True)
    rows = []
    for truth, voices in LANG_VOICES.items():
        for v, voice in enumerate(voices):
            for t in ("a", "b"):
                f = d / f"{truth}-{t}-{v}.wav"
                if not f.exists():
                    subprocess.run(["say", "-v", voice, "-o", str(f), f"--data-format=LEI16@{RATE}", "-f", str(B / "live" / f"{truth}-{t}.txt")], check=True)
                for secs in (60, 30, 10, 5):
                    got = {}
                    for loc in (ES, EN):
                        t0 = time.time()
                        o = subprocess.run([str(B / "apple/applelive"), "--pace", "0", "--limit", str(secs), f"{loc}={f}"], capture_output=True, text=True)
                        ev = [json.loads(l) for l in o.stdout.splitlines()]
                        c = [x for e in ev if e["ev"] == "res" and e["final"] for w, _, _, x in e["runs"] if norm(w) and x >= 0]
                        got[loc[:2]] = dict(conf=st.mean(c) if c else 0, words=len(c), secs=time.time() - t0, exit=o.returncode)
                    rows.append(dict(truth=truth, text=t, voice=voice, secs=secs, load=os.getloadavg()[0], **got))
    (d / "rows.json").write_text(json.dumps(rows, ensure_ascii=False, indent=1))
    print("load %.1f to %.1f" % (min(r["load"] for r in rows), max(r["load"] for r in rows)))
    for secs in (60, 30, 10, 5):
        q = [r for r in rows if r["secs"] == secs]
        right = [r[r["truth"]]["conf"] for r in q]
        wrong = [r["en" if r["truth"] == "es" else "es"]["conf"] for r in q]
        print(f"{secs} s: right {sum(a > b for a, b in zip(right, wrong))} of {len(q)}; confidence right {min(right):.2f} to {max(right):.2f}, "
              f"wrong {min(wrong):.2f} to {max(wrong):.2f}, smallest gap {min(a - b for a, b in zip(right, wrong)):.2f}; "
              f"both readings {st.median([r['es']['secs'] + r['en']['secs'] for r in q]):.1f} s")
    for r in rows:
        if r["secs"] == 60:
            print(" ", r["truth"], r["text"], r["voice"], {k: (round(r[k]["conf"], 2), r[k]["words"]) for k in ("es", "en")})


if __name__ == "__main__":
    R.mkdir(parents=True, exist_ok=True)
    if sys.argv[1] == "clips":
        clips()
    elif sys.argv[1] == "language":
        language()
    elif sys.argv[1] == "table":
        table()
    else:
        if sys.argv[1] == "english":
            subprocess.run([str(B / "apple/applelive"), "--install", EN], check=True)
            sys.argv[2:] = ["3", *ENGLISH]
        for k in range(1, int(sys.argv[2]) + 1):
            todo = sys.argv[3:] or list(MAIN)
            random.Random(k).shuffle(todo)  # another order each round, so load does not favour a case
            for c in todo:
                run(c, k)
