"""Blind rubric judge for cleanup outputs (theme A, thread 2, 17 December 2026).

Scores the pasted texts of several cleanup models (``hyperme-quality run --pasted FILE``)
against the speaker's own corrected text, with Claude Opus 5.5 as the judge. The judge is a
Claude model and Claude Haiku 5.5 is one of the candidates, so the judge may favour it. Three
things counter that:

- the judge never sees a model's name: candidates are "Text 1", "Text 2" ..., shuffled per
  sample with a fixed seed, and identical texts are judged once and share the score;
- the speaker's corrected text (the human ground truth) is the reference for every score;
- the edit-distance scores against that same text (flowbench --score-cleanup) are reported
  beside the judge's, and they involve no model at all.

A run may lack some samples (a rate limit, say): a sample is judged when two runs have it.

Usage (keys only from the environment; nothing is printed but numbers):

    python cleanup_judge.py --set DIR --pasted groq-20b=FILE --pasted haiku=FILE ... \
        --out scores.json [--limit N] [--effort low]

``DIR`` holds ``gold.json`` and, optionally, ``raw.json`` (the speech transcripts). ``--out``
gets per-sample scores keyed by model, never a text. Needs the ``anthropic`` package.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import random
import statistics
import sys
from pathlib import Path

import anthropic
from pydantic import BaseModel

MODEL = "claude-opus-5-5"
# USD per million tokens, Claude API, read 17 December 2026 (claude-api skill, models table).
PRICE_IN, PRICE_OUT = 4.00, 20.00
CRITERIA = ("faithful", "sentences", "paragraphs", "clean", "overall")

SYSTEM = """You judge the output of a dictation app. Someone spoke; a speech model wrote down \
what it heard (the transcript); a cleanup model turned that into the text that was pasted. You \
compare several candidate cleanups of the same dictation.

You also get the reference: the text the speaker wanted, which they corrected by hand. Treat it \
as the speaker's intent. A candidate does not need to match it word for word; a different \
choice that is equally correct and keeps the meaning is fine.

Score each candidate from 1 (bad) to 5 (as good as the reference) on:
- faithful: same meaning as the reference; nothing invented, nothing the speaker said dropped, \
not translated, not answered as if it were a question to you.
- sentences: sentence breaks and commas where the speaker meant them. A full stop in the middle \
of a sentence (often where the speaker paused to think) is a clear fault; so are run-on \
sentences that should be split.
- paragraphs: paragraph breaks where the reference has them (a change of topic in a long \
dictation). A short text that should be one paragraph scores 5 when it has no stray breaks.
- clean: hesitations and false starts removed, names and terms spelled as in the reference.
- overall: how little the speaker would have to fix before sending it.

Judge only the text. You are not told which system wrote which candidate."""


class Score(BaseModel):
    candidate: int
    faithful: int
    sentences: int
    paragraphs: int
    clean: int
    overall: int


class Verdict(BaseModel):
    scores: list[Score]


def load(path: Path) -> dict[str, str]:
    return json.loads(path.read_text())


def judge_one(client, sample, gold, raw, texts, seed, effort):
    """Returns ({text: score dict}, usage) for one sample's distinct candidate texts."""
    distinct = sorted(set(texts))
    random.Random(f"{seed}:{sample}").shuffle(distinct)
    parts = []
    if raw is not None:
        parts.append(f"<transcript>\n{raw}\n</transcript>")
    parts.append(f"<reference>\n{gold}\n</reference>")
    for i, text in enumerate(distinct, 1):
        parts.append(f'<candidate number="{i}">\n{text}\n</candidate>')
    parts.append(
        f"Score all {len(distinct)} candidates, one entry each, by candidate number."
    )
    response = client.messages.parse(
        model=MODEL,
        max_tokens=8000,
        system=SYSTEM,
        output_config={"effort": effort},
        messages=[{"role": "user", "content": "\n\n".join(parts)}],
        output_format=Verdict,
    )
    usage = (response.usage.input_tokens, response.usage.output_tokens)
    if response.stop_reason == "refusal" or response.parsed_output is None:
        return None, usage
    by_number = {s.candidate: s for s in response.parsed_output.scores}
    scored = {}
    for i, text in enumerate(distinct, 1):
        s = by_number.get(i)
        if s is not None:
            scored[text] = {c: getattr(s, c) for c in CRITERIA}
    return scored, usage


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", required=True, type=Path)
    ap.add_argument("--pasted", action="append", required=True, help="label=FILE")
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("--limit", type=int)
    ap.add_argument("--effort", default="low")
    ap.add_argument("--seed", default="a2")
    ap.add_argument("--workers", type=int, default=4)
    args = ap.parse_args()

    gold = load(args.set / "gold.json")
    raw_path = args.set / "raw.json"
    raw = load(raw_path) if raw_path.exists() else {}
    runs = {}
    for item in args.pasted:
        label, _, path = item.partition("=")
        runs[label] = load(Path(path))
    # A sample is judged when at least two runs have it (a run may lack some: rate limits).
    samples = [s for s in gold if sum(s in r for r in runs.values()) >= 2]
    if args.limit:
        samples = samples[: args.limit]

    client = anthropic.Anthropic()
    results: dict[str, dict[str, dict]] = {label: {} for label in runs}
    tokens_in = tokens_out = refused = 0

    def task(sample):
        texts = [r[sample] for r in runs.values() if sample in r]
        return sample, judge_one(
            client, sample, gold[sample], raw.get(sample), texts, args.seed, args.effort
        )

    with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
        for sample, (scored, (ti, to)) in pool.map(task, samples):
            tokens_in += ti
            tokens_out += to
            if scored is None:
                refused += 1
                continue
            for label in runs:
                if sample not in runs[label]:
                    continue
                s = scored.get(runs[label][sample])
                if s is not None:
                    results[label][sample] = s

    cost = tokens_in / 1e6 * PRICE_IN + tokens_out / 1e6 * PRICE_OUT
    args.out.write_text(
        json.dumps(
            {
                "judge": MODEL,
                "effort": args.effort,
                "samples": len(samples),
                "refused": refused,
                "tokens_in": tokens_in,
                "tokens_out": tokens_out,
                "usd": round(cost, 4),
                "scores": results,
            },
            indent=1,
        )
    )
    print(f"Judge {MODEL}, effort {args.effort}: {len(samples)} samples, {refused} refused, "
          f"{tokens_in} in / {tokens_out} out tokens, about USD {cost:.2f}")
    header = "| Model, language | Judged | " + " | ".join(CRITERIA) + " |"
    print(header)
    print("|" + "---|" * (len(CRITERIA) + 2))
    for label, scores in results.items():
        for lang in ("es", "en", "all"):
            rows = [v for k, v in scores.items() if lang == "all" or k.startswith(lang + "-")]
            if rows:
                means = [f"{statistics.mean(r[c] for r in rows):.2f}" for c in CRITERIA]
                print(f"| {label}, {lang} | {len(rows)} | " + " | ".join(means) + " |")
    return 0


if __name__ == "__main__":
    sys.exit(main())
