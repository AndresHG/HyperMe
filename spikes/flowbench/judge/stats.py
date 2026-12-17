"""Paired statistics over flowbench's per-clip counts (theme A, thread 2). Numbers only.

usage: stats.py speech <clips.jsonl> <sets.json> <baseline-run> [--groups G,...]
       stats.py cleanup <clips.jsonl> <sets.json> <baseline-run> [--groups G,...]
       stats.py judge <cleanup_judge.py output .json> <sets.json> <baseline-run> [--groups G,...]

`clips.jsonl` comes from `flowbench --score-speech/--score-cleanup ... --per-clip`; `sets.json`
maps each sample to its set. Groups: "voice" (p0 + gt, the owner's own voice), each set by name,
"es"/"en" within the owner's voice, and "all". For every run and group it prints n and the
measures, and against the baseline run a paired bootstrap 95% interval of the difference,
resampling clips (10,000 draws, fixed seed), on the clips both runs completed.

Speech measures: WER (word errors / gold words), names right (share of names in the gold text
that the transcript has), wrong names, "Hyper" kept. Cleanup measures: edits per 100 characters
(mean over clips), zero-edit clips, answered or ran on.
"""
import json
import random
import sys
from collections import defaultdict

DRAWS = 10_000
VOICE = {"p0", "gt"}


def load(path):
    rows = defaultdict(dict)
    for line in open(path):
        if line.strip():
            r = json.loads(line)
            rows[r["run"]][r["sample"]] = r
    return rows


def groups_of(sample, sets):
    s = sets.get(sample, "?")
    out = ["all", s]
    if s in VOICE:
        out += ["voice", "voice-" + sample[:2]]
    return out


def ratio(rows, num, den):
    d = sum(r[den] for r in rows)
    return None if d == 0 else sum(r[num] for r in rows) / d


def mean(rows, key):
    return None if not rows else sum(float(r[key]) for r in rows) / len(rows)


def boot(pairs, stat):
    """95% interval of stat(candidate) - stat(baseline), resampling paired clips."""
    rng = random.Random(7)
    n = len(pairs)
    diffs = []
    for _ in range(DRAWS):
        draw = [pairs[rng.randrange(n)] for _ in range(n)]
        a, b = stat([p[0] for p in draw]), stat([p[1] for p in draw])
        if a is not None and b is not None:
            diffs.append(a - b)
    diffs.sort()
    if not diffs:
        return None
    return diffs[int(0.025 * len(diffs))], diffs[int(0.975 * len(diffs)) - 1]


def fmt(x, pct=False):
    if x is None:
        return "–"
    return f"{100 * x:.1f}%" if pct else f"{x:.2f}"


def interval(lo_hi, pct):
    if lo_hi is None:
        return "–"
    lo, hi = lo_hi
    tie = " (tie)" if lo <= 0 <= hi else ""
    k = 100 if pct else 1
    return f"{k * lo:+.1f} to {k * hi:+.1f}{tie}"


def main():
    kind, clips, sets_path, base = sys.argv[1:5]
    want = None
    if "--groups" in sys.argv:
        want = sys.argv[sys.argv.index("--groups") + 1].split(",")
    sets = json.load(open(sets_path))
    if kind == "judge":
        # A cleanup_judge.py output: {"scores": {run: {sample: {criterion: score}}}}.
        scores = json.load(open(clips))["scores"]
        runs = {run: {k: {**v, "run": run, "sample": k} for k, v in by.items()}
                for run, by in scores.items()}
    else:
        runs = load(clips)
    if kind == "speech":
        measures = [
            ("WER", lambda rs: ratio(rs, "word_errors", "gold_words"), True),
            ("Names right", lambda rs: ratio(rs, "names_right", "names_expected"), True),
            ("Hyper kept", lambda rs: ratio(rs, "hyper_kept", "hyper_expected"), True),
        ]
        done = lambda r: not r["failed"]
        extra = lambda rs: f"{sum(r['names_wrong'] for r in rs)}"
        extra_name = "Wrong names"
        counts = lambda rs: (
            f"names {sum(r['names_right'] for r in rs)}/{sum(r['names_expected'] for r in rs)}, "
            f"Hyper {sum(r['hyper_kept'] for r in rs)}/{sum(r['hyper_expected'] for r in rs)}"
        )
    elif kind == "judge":
        measures = [
            ("Overall", lambda rs: mean(rs, "overall"), False),
            ("Faithful", lambda rs: mean(rs, "faithful"), False),
            ("Sentences", lambda rs: mean(rs, "sentences"), False),
        ]
        done = lambda r: True
        extra = lambda rs: f"{mean(rs, 'paragraphs'):.2f}"
        extra_name = "Paragraphs"
        counts = lambda rs: f"{sum(r['overall'] >= 4 for r in rs)}/{len(rs)} scored 4 or 5"
    else:
        measures = [
            ("Edits/100", lambda rs: mean(rs, "edits_per_100"), False),
            ("Zero-edit", lambda rs: mean(rs, "zero_edit"), True),
        ]
        done = lambda r: True
        extra = lambda rs: f"{sum(bool(r['ran_off']) for r in rs)}"
        extra_name = "Answered or ran on"
        counts = lambda rs: f"{sum(bool(r['zero_edit']) for r in rs)}/{len(rs)}"
    by_group = defaultdict(lambda: defaultdict(list))
    for run, samples in runs.items():
        for sample, r in samples.items():
            if done(r):
                for g in groups_of(sample, sets):
                    by_group[g][run].append(r)
    order = ["voice", "voice-es", "voice-en", "p0", "gt", "es30", "gen", "long", "all"]
    head = [m[0] for m in measures]
    print(
        "| Group | Run | n | "
        + " | ".join(head)
        + f" | {extra_name} | Counts | "
        + " | ".join(f"{h}: vs {base}, 95% interval" for h in head)
        + " |"
    )
    print("|---" * (4 + 2 * len(head) + 1) + "|")
    for g in [g for g in order if g in by_group and (want is None or g in want)]:
        for run in sorted(by_group[g], key=lambda r: (r != base, r)):
            rs = by_group[g][run]
            flag = " (small)" if len(rs) < 15 else ""
            cells = [fmt(f(rs), pct) for _, f, pct in measures]
            ivs = []
            for _, f, pct in measures:
                if run == base:
                    ivs.append("baseline")
                    continue
                b = runs[base]
                pairs = [
                    (r, b[r["sample"]])
                    for r in rs
                    if r["sample"] in b and done(b[r["sample"]])
                ]
                ivs.append(interval(boot(pairs, f), pct) + f" (n={len(pairs)})" if pairs else "–")
            print(
                f"| {g} | {run} | {len(rs)}{flag} | "
                + " | ".join(cells)
                + f" | {extra(rs)} | {counts(rs)} | "
                + " | ".join(ivs)
                + " |"
            )


if __name__ == "__main__":
    main()
