#!/usr/bin/env python3
"""Spec 1364, slice 0: reads the raw runs of scripts/pill-spike.sh and applies the rule of the
spec's section 7, written before any run. `--check` proves the arithmetic on made-up runs.

  pill-spike.py run DIR      # one run: "ok", or why it does not count
  pill-spike.py report DIR   # every run under DIR: the report, in Markdown
"""
import pathlib
import random
import re
import sys

WAYS = ["today", "child", "wide"]
MARKS = ["recording", "pill told", "pill in", "drawn pill"]
WINDOWS = {
    "today": r"hyper=96x96 pill=none ",
    "child": r"hyper=96x96 pill=120x32 ",
    "wide": r"hyper=184x96 pill=none ",
}
TAPS, LEAST = 40, 38
MEDIAN, P90, WORST_MEDIAN = 8.3, 16.7, 87.0  # ms
MEMORY, REST, LISTENING = 2.0, 0.10, 1.0  # MB, %, %
DRAWS = 4000


def quantile(values, p):
    values = sorted(values)
    at = (len(values) - 1) * p
    low = int(at)
    high = min(low + 1, len(values) - 1)
    return values[low] + (values[high] - values[low]) * (at - low)


def taps(text):
    """Each press with the ms to the first of each mark after it, before the next press."""
    marks = sorted((int(t), n) for n, t in (l.split("\t") for l in text.splitlines() if "\t" in l))
    found = []
    for at, name in marks:
        if name == "press":
            found.append({"at": at})
        elif found and name in MARKS and name not in found[-1]:
            found[-1][name] = (at - found[-1]["at"]) / 1e6
    return found


def wrong(run):
    """Why a run does not count, or None."""
    way = run.name.split("-")[1]
    log = run / "pill.log"
    lines = log.read_text().splitlines() if log.exists() else []
    wanted = ["tap"] + (["listening"] if run.name.startswith("cost") else [])
    for when in wanted:
        line = next((l for l in lines if l.startswith(when + " ")), "")
        if not re.search(WINDOWS[way], line):
            return f"the wrong window ({line or 'no line for ' + when})"
    if run.name.startswith("time"):
        timed = sum("drawn pill" in t for t in taps((run / "native.marks").read_text()))
        if timed < LEAST:
            return f"{timed} of {TAPS} taps timed"
    elif len((run / "native.idle").read_text().splitlines()) != 3:
        return "not every phase measured"
    load = (run / "load").read_text().split()
    if max(float(load[0]), float(load[1])) > float(load[2]) / 4:
        return f"load {load[0]} to {load[1]} on {load[2]} cores"
    return None


def interval(ours, theirs, p):
    """The difference at quantile `p` of the pooled taps, with 95% by resampling within each run."""
    pool = lambda runs: [t for run in runs for t in run]
    seen = quantile(pool(ours), p) - quantile(pool(theirs), p)
    rng = random.Random(1364)
    again = lambda runs: [t for run in runs for t in rng.choices(run, k=len(run))]
    draws = [quantile(again(ours), p) - quantile(again(theirs), p) for _ in range(DRAWS)]
    return seen, quantile(draws, 0.025), quantile(draws, 0.975)


def timing(way, runs, mark="drawn pill"):
    """passed, failed or cannot tell, with each limit's row. `runs[way]` is one list per block."""
    rows, verdicts = [], []
    for p, limit in [(0.5, MEDIAN), (0.9, P90)]:
        seen, low, high = interval(runs[way], runs["today"], p)
        blocks = [quantile(a, p) - quantile(b, p) for a, b in zip(runs[way], runs["today"])]
        unsure = high - low > limit or max(blocks) - min(blocks) > limit
        verdict = "cannot tell" if unsure else "passed" if high < limit else "failed"
        verdicts.append(verdict)
        rows.append(
            f"| {way} | {mark}, {'median' if p == 0.5 else '90th'} | {seen:+.1f} | {low:+.1f} to {high:+.1f} "
            f"| {', '.join(f'{b:+.1f}' for b in blocks)} | under {limit} | {verdict} |")
    return rows, verdicts


def overall(verdicts):
    return next((v for v in ("failed", "cannot tell") if v in verdicts), "passed")


def report(folder):
    runs = sorted(r for r in folder.iterdir() if r.is_dir() and r.name.split("-")[0] in ("time", "cost"))
    out = ["# The black pill's timing run (spec 1364, slice 0)", ""]
    out += [l for l in (folder / "machine").read_text().splitlines()] if (folder / "machine").exists() else []
    bad = {r.name: wrong(r) for r in runs}
    out += ["", "| Run | Counts |", "| --- | --- |"]
    out += [f"| {name} | {'yes' if why is None else 'no: ' + why} |" for name, why in bad.items()]
    timed = {w: [taps((r / "native.marks").read_text()) for r in runs if r.name.startswith(f"time-{w}-")] for w in WAYS}
    unsure = {w: any(why for name, why in bad.items() if f"-{w}-" in name) for w in WAYS}
    verdict = {w: [] for w in WAYS}
    # A run's first tap builds what the rest reuse: apart.
    pick = lambda way, mark: [[t[mark] for t in run[1:] if mark in t] for run in timed[way]]
    if all(timed[w] and all(pick(w, "drawn pill")) for w in WAYS):
        out += ["", "| Key-down to, ms | Way | Median | 90th | First tap of each run |", "| --- | --- | --- | --- | --- |"]
        for mark in MARKS:
            for way in WAYS:
                pool = [t for run in pick(way, mark) for t in run]
                first = ", ".join(f"{run[0][mark]:.1f}" for run in timed[way] if mark in run[0])
                out.append(f"| {mark} | {way} | {quantile(pool, 0.5):.1f} | {quantile(pool, 0.9):.1f} | {first} |")
        drawn = {w: pick(w, "drawn pill") for w in WAYS}
        medians = {w: quantile([t for run in drawn[w] for t in run], 0.5) for w in WAYS}
        out += ["", "| Way | Against today | Difference, ms | 95% | Each block | Limit | |", "| --- | --- | --- | --- | --- | --- | --- |"]
        for way in WAYS[1:]:
            rows, verdicts = timing(way, drawn)
            out += rows
            verdict[way] += verdicts
            if medians[way] > WORST_MEDIAN:
                verdict[way].append("cannot tell" if medians["today"] > WORST_MEDIAN else "failed")
            guard = interval(pick(way, "recording"), pick("today", "recording"), 0.5)
            if guard[2] > MEDIAN:
                out.append(f"\n**Stop and look:** `recording` itself is later with {way} (up to {guard[2]:+.1f} ms).\n")
            between = [t["pill in"] - t["pill told"] for run in timed[way] for t in run[1:] if "pill in" in t]
            out.append(f"| {way} | told to in, median | {quantile(between, 0.5):.1f} | | | | |")
        if medians["today"] > WORST_MEDIAN:
            out.append(f"\nToday's pill is itself over {WORST_MEDIAN} ms: that limit rejects nothing here.\n")
    cost = {w: [[l.split() for l in (r / "native.idle").read_text().splitlines()] for r in runs if r.name.startswith(f"cost-{w}-") and (r / "native.idle").exists()] for w in WAYS}
    cost = {w: [{row[0]: (float(row[3]), float(row[4])) for row in run} for run in cost[w]] for w in WAYS}
    if all(cost[w] and all(len(run) == 3 for run in cost[w]) for w in WAYS):
        rest = lambda run: max(run["still"][1], run["alive"][1])
        base = min(run["still"][0] for run in cost["today"])
        slow = any(rest(r) > REST or r["listening"][1] > LISTENING for r in cost["today"])
        out += ["", "| App alone | Memory at rest | CPU at rest | CPU listening |", "| --- | --- | --- | --- |"]
        for way in WAYS:
            for run in cost[way]:
                out.append(f"| {way} | {run['still'][0]:.1f} MB | {rest(run):.3f}% | {run['listening'][1]:.3f}% |")
                if way == "today":
                    continue
                verdict[way].append("passed" if run["still"][0] - base <= MEMORY else "failed")
                over = rest(run) > REST or run["listening"][1] > LISTENING
                verdict[way].append(("cannot tell" if slow else "failed") if over else "passed")
    out += ["", "| Way | |", "| --- | --- |"]
    result = {}
    for way in WAYS[1:]:
        # Two verdicts of time and four of cost, or part of the check is missing.
        whole = len(verdict[way]) >= 6 and not unsure[way] and not unsure["today"]
        result[way] = overall(verdict[way] + ([] if whole else ["cannot tell"]))
        out.append(f"| {way} | {result[way]} |")
    choice = next((w for w in WAYS[1:] if result[w] == "passed"), None)
    out += ["", f"By the rule: **{choice}**." if choice else "By the rule: **none**; the numbers go to the owner.", ""]
    return "\n".join(out)


def check():
    import tempfile

    def made(folder, late, spread=0.0, memory=0.0, windows=None, load="1 1 8"):
        rng = random.Random(7)
        for way in WAYS:
            line = {"today": "hyper=96x96 pill=none", "child": "hyper=96x96 pill=120x32", "wide": "hyper=184x96 pill=none"}[way]
            for block in range(1, 5):
                run = folder / f"time-{way}-{block}"
                run.mkdir()
                text = ""
                for n in range(TAPS):
                    at = n * 1_600_000_000 + 10**12
                    drawn = 70 + rng.uniform(-3, 3) + (late + spread * (block - 2) if way == "child" else 0)
                    for name, ms in [("press", 0), ("recording", 45), ("pill told", 46), ("pill in", 47), ("drawn pill", drawn)]:
                        text += f"{name}\t{at + int(ms * 1e6)}\n"
                (run / "native.marks").write_text(text)
                (run / "pill.log").write_text(f"tap {windows or line} windows=1\n")
                (run / "load").write_text(load)
            for turn in (1, 2):
                run = folder / f"cost-{way}-{turn}"
                run.mkdir()
                mb = 26 + (memory if way == "child" else 0)
                (run / "native.idle").write_text(f"still 60 0.05 {mb} 0.05 100\nalive 60 0.06 {mb} 0.06 80\nlistening 60 0.7 {mb} 0.7 80\n")
                (run / "pill.log").write_text(f"tap {line} windows=1\nlistening {line} windows=1\n")
                (run / "load").write_text(load)
        return report(folder)

    cases = [
        (dict(late=0), "**child**"), (dict(late=12), "**wide**"), (dict(late=0, spread=5), "**wide**"),
        (dict(late=0, memory=3), "**wide**"), (dict(late=0, windows="hyper=96x96 pill=none"), "**none**"),
        (dict(late=0, load="1 5 8"), "**none**"),
    ]
    for options, wanted in cases:
        with tempfile.TemporaryDirectory() as folder:
            text = made(pathlib.Path(folder), **options)
        assert f"By the rule: {wanted}" in text, f"{options}\n{text}"
    print("pill-spike: all passed")


if __name__ == "__main__":
    if sys.argv[1:] == ["--check"]:
        check()
    elif len(sys.argv) == 3 and sys.argv[1] == "run":
        why = wrong(pathlib.Path(sys.argv[2]))
        print(why or "ok")
        sys.exit(1 if why else 0)
    elif len(sys.argv) == 3 and sys.argv[1] == "report":
        print(report(pathlib.Path(sys.argv[2])))
    else:
        sys.exit(__doc__)
