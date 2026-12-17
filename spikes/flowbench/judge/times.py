"""Estimated time from key release to cleaned text, per clip (theme A, thread 2). Numbers only.

usage: times.py <sets.json> <label>=<speech.jsonl>[+<speech.jsonl>...]:<cleanup.log>[+<cleanup.log>...] ...

For each pipeline, each clip's speech time (`stt_ms` in flowbench's --speech-json lines: final
text after key release) is added to the same clip's cleanup time (`total` in a `hyperme-quality
run` log, a replay, so cleanup only), and percentiles are taken over those per-clip totals. The
two were measured in separate runs, so the total is an estimate, not an end-to-end measurement.
A cleanup log of "-" means no cleanup (speech time only). A fallback (the cleanup missed its
deadline or failed, and the transcript was pasted) counts at the time it took; a request the
provider refused for quota (HTTP 429) never ran and is left out.
"""
import json
import re
import sys
from collections import defaultdict

LINE = re.compile(r"^(\S+)\s+stt\s+\d+ ms\s+first\s+\S+\s+total\s+(\d+)(.*)$")
VOICE = {"p0", "gt"}


def speech(paths):
    out = {}
    for path in paths.split("+"):
        for line in open(path):
            if line.strip():
                r = json.loads(line)
                if r.get("raw") is not None and r.get("stt_ms") is not None:
                    out[r["sample"]] = r["stt_ms"]
    return out


def cleanup(paths):
    out = {}
    if paths == "-":
        return None
    for path in paths.split("+"):
        for line in open(path):
            m = LINE.match(line.strip())
            if m and "HTTP 429" not in m.group(3):
                out[m.group(1)] = (int(m.group(2)), "FALLBACK" in m.group(3))
    return out


def pct(values, p):
    values = sorted(values)
    return values[min(len(values) - 1, int(round(p / 100 * (len(values) - 1))))]


def main():
    sets = json.load(open(sys.argv[1]))
    print(
        "| Pipeline | Group | n | Speech p50 / p90 | Cleanup p50 / p90 | Total p50 / p90 "
        "| Over 800 ms | Cleanup fallbacks |"
    )
    print("|---|---|---|---|---|---|---|---|")
    for spec in sys.argv[2:]:
        label, _, rest = spec.partition("=")
        sp, _, cl = rest.partition(":")
        s, c = speech(sp), cleanup(cl or "-")
        groups = defaultdict(list)
        for sample, ms in s.items():
            if c is not None and sample not in c:
                continue
            clean_ms, fell = c[sample] if c is not None else (0, False)
            row = (ms, clean_ms, ms + clean_ms, fell)
            g = sets.get(sample, "?")
            for key in ["all", "voice" if g in VOICE else None, "es30" if g == "es30" else None]:
                if key:
                    groups[key].append(row)
        for key in ["voice", "es30", "all"]:
            rows = groups.get(key)
            if not rows:
                continue
            col = lambda i: [r[i] for r in rows]
            over = sum(r[2] > 800 for r in rows)
            fell = sum(r[3] for r in rows)
            clean = (
                f"{pct(col(1), 50)} / {pct(col(1), 90)}" if c is not None else "none"
            )
            print(
                f"| {label} | {key} | {len(rows)} | {pct(col(0), 50)} / {pct(col(0), 90)} | "
                f"{clean} | {pct(col(2), 50)} / {pct(col(2), 90)} | {over}/{len(rows)} | "
                f"{fell}/{len(rows) if c is not None else 0} |"
            )


if __name__ == "__main__":
    main()
