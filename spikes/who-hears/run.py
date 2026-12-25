"""The run of docs/research/2026-12-25-who-hears-a-voice.md, by its rule as written. README.md has the commands, in order.
Never downloads. Opens no microphone, no system sound, no window, and asks no permission."""
import hashlib, json, os, statistics, subprocess, sys, threading, time
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "localmeet"))
ORDER = ["level", "earshot", "classifier"]  # in a tie, the first wins
# The six lines of each, the one that says yes most easily first.
LINES = {"level": [(m, t) for m in (6, 9, 12) for t in (.2, .4)],
         "earshot": [(s, t) for s in (.3, .5, .7) for t in (.16, .32)],
         "classifier": [(c, w) for c in (.2, .4, .6) for w in (1, 3)]}
SAID = {"level": "{} dB over the floor for {} s of 2", "earshot": "score {} for {} s of 1", "classifier": "confidence {} in a window of {} s"}
PIECES = {"level": (.1, 20), "earshot": (.016, 62)}  # seconds of a piece, and how many make 2 seconds and 1 second
SPEECH, FALSE = ("normal", "soft", "far", "noise"), ("keys", "music")
RUST, SWIFT = HERE / "target/release/who-hears", HERE / "classifier"


def tool(option, *what, windows="1,3"):
    start = [str(SWIFT), str(HERE / "labels.txt"), windows] if option == "classifier" else [str(RUST), option]
    return start + [str(w) for w in what]


# --- What counts as a yes, and the rule. Plain functions: `dry` proves them.

def yes(option, line, got, since=0.0, until=1e9):
    """When a line first says yes with sound that ends after `since`, or None. The floor has still heard all that came before."""
    if option == "classifier":
        return next((t for t, c in got["windows"][str(line[1])] if since < t <= until and c >= line[0]), None)
    step, window = PIECES[option]
    need, hits = round(line[1] / step), []
    for i, score in enumerate(got["scores"]):
        end = (i + 1) * step
        if since < end <= until and score >= line[0]:
            hits.append(i)
            if len(hits) >= need and i - hits[-need] < window:
                return round(end, 3)
    return None


def answer(option, line, item, got):
    """Yes or no for one file. A failure is always the wrong answer: a voice missed, or an empty call kept open."""
    if "error" in got:
        return item["kind"] not in SPEECH + ("talk", "spain")
    return yes(option, line, got, item["first"]) is not None


def count(option, line, items, heard):
    c = {}
    for item, got in zip(items, heard):
        row = c.setdefault(item["kind"], [0, 0])
        row[0] += answer(option, line, item, got)
        row[1] += 1
    return c


def pick(counts):
    """The tuning. `counts`: one for each line, from the one that says yes most easily. The place of the line, or None."""
    left = [i for i, c in enumerate(counts) if c["zeros"][0] == 0 and c["empty"][0] <= 1]
    return min(left, key=lambda i: (-sum(counts[i][k][0] for k in SPEECH + ("talk",)), sum(counts[i][k][0] for k in FALSE), i), default=None)


def broken(c, cost):
    """The limits that an option breaks. None broken and it is in."""
    why = [f"{k}: {c[k][0]} of {c[k][1]}" for k, may_miss in (("soft", 0), ("far", 0), ("normal", 1), ("noise", 1), ("talk", 0)) if c[k][0] < c[k][1] - may_miss]
    why += [f"{k} taken for a voice: {c[k][0]} of {c[k][1]}" for k, may in (("zeros", 0), ("empty", 1)) if c[k][0] > may]
    if max(cost["first"]) > 3000:
        why.append(f"first load {max(cost['first']):.0f} ms")
    if cost["core"] > 15 or cost["peak"] > 400:
        why.append(f"{cost['core']:.1f}% of a core, {cost['peak']:.0f} MB")
    if cost["after"] - cost["before"] > 10:
        why.append(f"{cost['after'] - cost['before']:.0f} MB not given back")
    return why


def best(false):
    """`false`: the yeses on keys and music of those left. Within 4 of the best is a tie, and in a tie the first of ORDER wins."""
    return next((o for o in ORDER if o in false and false[o] <= min(false.values()) + 4), None)


def verdict(false):
    if not false:
        return "None of the three is left: the second round."
    others = best({o: n for o, n in false.items() if o != "level"})
    if "level" not in false:
        return f"The winner is {others}."
    return f"The owner chooses between the careful level (recommended) and {others or 'nothing else: no other passed'}."


# --- The steps.

def check(data, note):
    """Every file there, of its size and fingerprint. `--note` writes down a fingerprint its publisher does not give, once."""
    path, bad = HERE / "sources.json", 0
    sources = json.loads(path.read_text())
    for s in sources:
        f, kind = data / s["file"], "sha1" if "sha1" in s else "sha256"
        if not f.exists():
            why = f"MISSING, {s['bytes'] / 1e6:.1f} MB: {s['url']}"
        elif f.stat().st_size != s["bytes"]:
            why = f"WRONG SIZE: {f.stat().st_size}, not {s['bytes']}"
        else:
            with open(f, "rb") as r:
                is_ = hashlib.file_digest(r, kind).hexdigest()
            if note and s[kind] is None:
                s[kind] = is_
            why = "good" if s[kind] == is_ else f"NO FINGERPRINT YET: {is_}" if s[kind] is None else f"WRONG FINGERPRINT: {is_}"
        bad += why != "good"
        print(f"{s['file']}: {why}")
    if note:
        path.write_text("[\n " + ",\n ".join(json.dumps(s, ensure_ascii=False) for s in sources) + "\n]\n")
    if bad:
        raise SystemExit(f"{bad} of {len(sources)} files are not ready")


def hear(option, files):
    """What the option gave for each file: an error is an answer too. A program that dies or leaves a file out stops the run,
    before anything is written: that is not the detector failing."""
    r = subprocess.run(tool(option, "hear", *files), stdout=subprocess.PIPE, text=True)
    if r.returncode:
        raise SystemExit(f"{option} ended with {r.returncode} after {len(r.stdout.splitlines())} of {len(files)} files: nothing is kept")
    got = {g["n"]: g for g in map(json.loads, r.stdout.splitlines())}
    if sorted(got) != list(range(len(files))):
        raise SystemExit(f"{option} answered {len(got)} of {len(files)} files: nothing is kept")
    return [got[n] for n in range(len(files))]


def heard(out, which):
    items = json.loads((out / f"{which}.json").read_text())["items"]
    return items, {o: hear(o, [out / which / i["file"] for i in items]) for o in ORDER}


def tune(out):
    if (out / "lines.json").exists():
        raise SystemExit("the lines are written down already")
    items, by = heard(out, "tune")
    kinds, lines = SPEECH + ("talk", "keys", "music", "quiet", "zeros", "empty", "typing"), {}
    print("| Option | Line | " + " | ".join(kinds) + " | |\n| --- | --- |" + " --- |" * (len(kinds) + 1))
    for o in ORDER:
        counts = [count(o, line, items, by[o]) for line in LINES[o]]
        place = pick(counts)
        lines[o] = None if place is None else LINES[o][place]
        for i, c in enumerate(counts):
            print(f"| {o} | {SAID[o].format(*LINES[o][i])} | " + " | ".join(f"{c[k][0]} of {c[k][1]}" for k in kinds) + f" | {'**taken**' if i == place else ''} |")
    (out / "lines.json").write_text(json.dumps(lines))
    print("\nFailures:", {o: sum("error" in g for g in by[o]) for o in ORDER})
    print("Out, with no line left:", [o for o in ORDER if lines[o] is None] or "none")


def pace(command):
    """Five minutes of two sides at real speed: share of a core and memory, and memory 10 s after it is let go."""
    from live_bench import ps
    from usage import footprint
    run, now, seen = subprocess.Popen(command, stdout=subprocess.PIPE, text=True), [""], {}
    threading.Thread(target=lambda: [now.__setitem__(0, l.strip()) for l in run.stdout], daemon=True).start()
    while run.poll() is None:
        phase, rows = now[0], list(ps())
        mine = next(((t, footprint(p)) for p, t, _, _ in rows if p == run.pid), None)
        if mine and mine[1] is not None:
            # aned is Apple's service for its models: the system's, so what it adds is what all programs ask of it.
            seen.setdefault(phase, []).append((time.time(), *mine, *[sum(v) for v in zip((0, 0), *[(t, m) for _, t, m, c in rows if c == "aned"])]))
        time.sleep(.5)
    if run.returncode or not all(p in seen for p in ("ready", "hearing", "released")):
        raise SystemExit(f"the run at real speed failed: {command}")
    first, last = seen["hearing"][0], seen["hearing"][-1]
    secs, before = last[0] - first[0], seen["ready"][-1]
    late = [s for s in seen["released"] if s[0] - seen["released"][0][0] >= 10]
    return dict(core=100 * (last[1] - first[1] + last[3] - first[3]) / secs, before=before[2],
                peak=max(s[2] + max(0, s[4] - before[4]) for s in seen["hearing"]), after=late[0][2], secs=secs)


def cost(out):
    """Only with tuning sound: the judging set stays closed."""
    lines, items = json.loads((out / "lines.json").read_text()), json.loads((out / "tune.json").read_text())["items"]
    a, b = [out / "tune" / i["file"] for i in items if i["kind"] == "empty"][:2]
    costs = {}
    for o in ORDER:
        if lines[o]:
            w = str(lines[o][1])
            loads = [json.loads(subprocess.run(tool(o, "load", a, windows=w), stdout=subprocess.PIPE, text=True, check=True).stdout) for _ in range(10)]
            costs[o] = dict(first=[l["first"] for l in loads], second=[l["second"] for l in loads], **pace(tool(o, "pace", a, b, windows=w)))
            print(o, costs[o], flush=True)
    (out / "costs.json").write_text(json.dumps(costs))


def held(rounds, before, aned):
    """The limits of the classifier's three calls in one process, written before the run: section 8 of the spec, the plan's 10 MB
    10 seconds after a call, and the same 2 minutes after it, for the spec's "the same as before it"."""
    why = [f"call {n + 1}: {r['core']:.1f}% of a core" for n, r in enumerate(rounds) if r["core"] > 15]
    why += [f"call {n + 1}: {r['peak']:.0f} MB at most" for n, r in enumerate(rounds) if r["peak"] > 400]
    for key, when in (("ten", "10 seconds"), ("after", "2 minutes")):
        why += [f"call {n + 1}: {r[key] - before:.0f} MB more, {when} after it" for n, r in enumerate(rounds) if r[key] - before > 10]
    return why + ([f"Apple's service: {rounds[-1]['aned'] - aned:.0f} MB more at the end"] if rounds[-1]["aned"] - aned > 10 else [])


def rounds(out):
    """What Apple's classifier costs over three calls of 5 minutes in one process, 2 minutes apart. Tuning sound only."""
    from live_bench import ps
    from usage import footprint
    line, items = json.loads((out / "lines.json").read_text())["classifier"], json.loads((out / "tune.json").read_text())["items"]
    a, b = [out / "tune" / i["file"] for i in items if i["kind"] == "empty"][:2]
    run, phases, load = subprocess.Popen(tool("classifier", "rounds", a, b, windows=str(line[1])), stdout=subprocess.PIPE, text=True), [], []
    threading.Thread(target=lambda: [phases.append((l.strip(), [])) for l in run.stdout], daemon=True).start()
    diary, told = open(out / "rounds.log", "w", buffering=1), 0.0  # stays in `out`: it may name the programs of whose Mac it is
    while run.poll() is None:
        phase, rows = phases[-1] if phases else None, list(ps())
        mine = next(((t, footprint(p)) for p, t, _, _ in rows if p == run.pid), None)
        if phase and phase is phases[-1] and mine and mine[1] is not None:  # taken inside one phase, whole
            phase[1].append((time.time(), *mine, *[sum(v) for v in zip((0, 0), *[(t, m) for _, t, m, c in rows if c == "aned"])]))
            load.append((len(phases), os.getloadavg()[0]))
            print(time.strftime("%H:%M:%S", time.gmtime()), len(phases), phase[0], f"load {load[-1][1]:.2f}, {mine[1]} MB, Apple's service {phase[1][-1][4]} MB", file=diary)
        if os.getloadavg()[0] >= 8 and time.time() - told >= 15:  # why it is spoiled: the five busiest, every 15 s at most
            told = time.time()
            busy = subprocess.run(["ps", "-Aro", "%cpu=,ucomm="], capture_output=True, text=True).stdout.splitlines()[:5]
            print(time.strftime("%H:%M:%S", time.gmtime()), "BUSY", "; ".join(" ".join(b.split()) for b in busy), file=diary)
        time.sleep(.5)
    if run.returncode or [p for p, _ in phases] != ["ready"] + ["loading", "hearing", "released"] * 3 or not phases[0][1] or any(not s for p, s in phases if p in ("hearing", "released")):
        raise SystemExit("the three calls did not end well: nothing is judged")
    _, _, before, _, aned = phases[0][1][-1]
    got = []
    for (_, loads), (_, on), (_, off) in zip(phases[1::3], phases[2::3], phases[3::3]):
        ten, two = (next(s for s in off if s[0] - off[0][0] >= wait) for wait in (10, 120))
        got.append(dict(core=100 * (on[-1][1] - on[0][1] + on[-1][3] - on[0][3]) / (on[-1][0] - on[0][0]),
                        peak=max(s[2] + max(0, s[4] - aned) for s in loads + on), ten=ten[2], after=two[2], aned=two[4]))
    print(f"before: {before:.0f} MB, Apple's service {aned:.0f} MB; load {min(l for _, l in load):.1f} to {max(l for _, l in load):.1f}")
    for n, r in enumerate(got):
        print(f"call {n + 1}: {r['core']:.1f}% of a core, {r['peak']:.0f} MB at most; after 10 s {r['ten']:.0f} MB, after 2 minutes {r['after']:.0f} MB, Apple's service {r['aned']:.0f} MB; load up to {max(l for p, l in load if (p - 2) // 3 == n):.1f}")
    print("NOT COUNTED: the load went to 8 or over" if max(l for _, l in load) >= 8 else "limits broken: " + ("; ".join(held(got, before, aned)) or "none"))


def judge(out):
    """Heard once, with the lines fixed. Asked again, it prints the same answers again and hears nothing."""
    lines, costs = json.loads((out / "lines.json").read_text()), json.loads((out / "costs.json").read_text())
    items, kept = json.loads((out / "judge.json").read_text())["items"], out / "judged.json"
    by = json.loads(kept.read_text()) if kept.exists() else heard(out, "judge")[1]
    kept.write_text(json.dumps(by))
    tables(items, by, lines, costs)


def tables(items, by, lines, costs):
    options = [o for o in ORDER if lines[o]]
    counts = {o: count(o, lines[o], items, by[o]) for o in options}
    row = lambda name, cells: print(f"| {name} | " + " | ".join(str(c) for c in cells) + " |")
    head = lambda title, first: print(f"\n## {title}\n\n| {first} | " + " | ".join(options) + " |\n| --- |" + " --- |" * len(options))
    share = lambda o, want: "{} of {}".format(*[sum(v) for v in zip((0, 0), *[(answer(o, lines[o], i, g), 1) for i, g in zip(items, by[o]) if want(i)])])
    head("Yeses, by kind", "Kind")
    row("its line", [SAID[o].format(*lines[o]) for o in options])
    for k in SPEECH + ("talk", "keys", "music", "quiet", "zeros", "empty", "typing", "spain"):
        row(k, [share(o, lambda i: i["kind"] == k) for o in options])
    row("Failures", [sum("error" in g for g in by[o]) for o in options])
    row("Nothing (today)", ["no meeting is ever closed"] * len(options))
    head("The same, in parts", "Part")
    parts = [("lang", ("es", "en")), ("codec", (False, True)), ("short", (False, True)), ("made", (False, True)), ("room", (-65, -60, -55)),
             ("under", ("keys", "murmur", "fan")), ("sung", (False, True)), ("away", (False, True)), ("at_once", (False, True))]
    for k in SPEECH + ("talk", "keys", "music", "quiet", "zeros"):
        for part, values in parts:
            for v in values:
                want = lambda i: i["kind"] == k and i.get(part) == v
                if any(map(want, items)) and not all(want(i) for i in items if i["kind"] == k):
                    row(f"{k}, {part} {v}", [share(o, want) for o in options])
    head("When, and who", "What")
    speech = [n for n, i in enumerate(items) if i["kind"] in SPEECH]
    good = lambda o, n: "error" not in by[o][n]
    early = lambda o, kinds: sum(good(o, n) and yes(o, lines[o], by[o][n], 0, 5) is not None for n, i in enumerate(items) if i["clip"] and i["kind"] in kinds)
    for k in SPEECH:
        row(f"yes in the 5 s before a voice, {k}", [f"{early(o, (k,))} of {sum(i['kind'] == k for i in items)}" for o in options])
    row("yes in the 5 s before keys or music", [f"{early(o, FALSE)} of {sum(i['kind'] in FALSE for i in items)}" for o in options])
    late = {o: [t - items[n]["first"] for n in speech if good(o, n) and (t := yes(o, lines[o], by[o][n], items[n]["first"])) is not None] for o in options}
    row("seconds after the first word, median and worst", [f"{statistics.median(late[o]):.1f}, {max(late[o]):.1f}" if late[o] else "-" for o in options])
    for lang in ("es", "en"):
        real = {n: items[n]["who"] for n in speech if items[n]["lang"] == lang and not items[n].get("made")}
        row(f"people with none missed, {lang}", [f"{len(set(real.values()) - {w for n, w in real.items() if not answer(o, lines[o], items[n], by[o][n])})} of {len(set(real.values()))}" for o in options])
    head("Cost", "What")
    row("first load in a new process, median and worst of 10, ms", [f"{statistics.median(costs[o]['first']):.0f}, {max(costs[o]['first']):.0f}" for o in options])
    row("second load, ms", [f"{statistics.median(costs[o]['second']):.0f}, {max(costs[o]['second']):.0f}" for o in options])
    row("two sides at real speed, % of a core", [f"{costs[o]['core']:.1f}" for o in options])
    row("memory before, at most, and 10 s after, MB", [f"{costs[o]['before']:.0f}, {costs[o]['peak']:.0f}, {costs[o]['after']:.0f}" for o in options])
    head("The rule", "What")
    why = {o: broken(counts[o], costs[o]) for o in options}
    false = {o: sum(counts[o][k][0] for k in FALSE) for o in options}
    row("limits broken", ["; ".join(why[o]) or "none" for o in options])
    row("yeses on keys and music", [false[o] for o in options])
    print("\nOut since the tuning:", [o for o in ORDER if not lines[o]] or "none")
    print("\n**" + verdict({o: false[o] for o in options if not why[o]}) + "**")
    print("\nMost clips of one kind heard by one person:", max(Counter((i["kind"], i["who"]) for i in items if i["kind"] in SPEECH).values()))


def main():
    what, *rest = sys.argv[1:] or ["help"]
    os.umask(0o077)
    data = Path(os.environ.get("WHO_HEARS", "~/.hyperme-private/who-hears")).expanduser().resolve()
    if HERE.parents[1] in data.parents:
        raise SystemExit("the sound stays out of the repository: give WHO_HEARS another folder")
    out = data / "out"
    if what == "check":
        check(data, "--note" in rest)
    elif what == "make":
        import sound
        check(data, False)
        out.mkdir(exist_ok=True)
        sets = {which: sound.make(data, out, which) for which in ("tune", "judge")}
        if why := sound.wrong(sets["tune"]["items"], sets["judge"]["items"]):
            raise SystemExit("the sets are not as the plan says, and are not to be used:\n" + "\n".join(why))
        for which, made in sets.items():  # without these lists no other step begins
            (out / f"{which}.json").write_text(json.dumps(made, ensure_ascii=False, indent=1))
            print(which, len(made["items"]), "files", made["sha256"])
    elif what in ("tune", "cost", "judge", "rounds"):
        {"tune": tune, "cost": cost, "judge": judge, "rounds": rounds}[what](out)
    elif what == "dry":
        import dry
        dry.main()
    else:
        raise SystemExit("run.py check [--note] | make | tune | cost | judge | rounds | dry")


if __name__ == "__main__":
    main()
