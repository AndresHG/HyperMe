"""Blind judge of the fields a voice command filled (issue #1037, 18 December 2026).

``flowbench --split`` keeps each case's stage 3 call (tool and arguments) in
``target/split*.jsonl``. The bench itself checks the tool, the task count and the day; this
judge reads the rest: is every title in the speaker's own words and language, is anything
invented or dropped, are times and dates what the words said, are names kept as said.

Claude Opus 5.5 judges. It never sees a setup's name: per case, the distinct calls of run 1
whose tool was right are shuffled with a fixed seed and shown as "Call 1", "Call 2" ...;
identical calls are judged once and share the score. Haiku 5.5 is one of the candidates, so
the judge may favour Claude's style; the per-case pass mark (would the speaker accept the card
as it is?) is the number to read, and the bench's own checks need no model at all.

The cases are synthetic, written for the bench (commands.json, routing.json), never anyone's
words. Usage (key from the environment; prints numbers only):

    python fields_judge.py --calls ../target/split.jsonl --cases ../commands.json \
        --cases ../routing.json \
        --out ../target/split-judge.json

A second judge from another family (OpenAI, ``--judge openai:gpt-6.2-sol``) scores a seeded
sample of the same cases (``--sample N``, half in each language), so ``agreement.py`` can show
how far the two agree and whether either favours its own family's candidates.

Needs the ``anthropic`` package, and ``openai`` for an OpenAI judge.
"""

from __future__ import annotations

import argparse
import collections
import concurrent.futures
import json
import random
import statistics
import sys
from pathlib import Path

import anthropic
from pydantic import BaseModel

# USD per million tokens, input and output: Claude API (claude-api skill, models table) and
# OpenAI (OpenRouter's public list, which carries OpenAI's own price), read 18 December 2026.
PRICES = {
    "anthropic:claude-opus-5-5": (4.00, 20.00),
    "openai:gpt-6.2-sol": (2.00, 10.00),
}

SYSTEM = """You check what a voice assistant understood from a spoken command. The speaker \
said the words; the assistant chose a tool (already known to be the right kind of action) and \
filled in its fields. You get the words, the moment they were said, and several candidate calls.

For each candidate decide:
- fields: 1 to 5. 5 means every field is what the speaker meant: titles in the speaker's own \
words and language (a light tidy-up is fine; a translation, a rewrite that changes meaning, or a \
dropped name is not), nothing invented, nothing the speaker asked for left out (each task when \
there are several, a time, a person, a repository or calendar when named), dates and times as the \
words said them for that moment. 1 means the card would be wrong in a way that matters.
- accept: true when the speaker would confirm the card as it is, false when they would have to \
fix something first.

Judge only the call. You are not told which system made which candidate."""


class Score(BaseModel):
    candidate: int
    fields: int
    accept: bool


class Verdict(BaseModel):
    scores: list[Score]


def canonical(call: dict) -> str:
    return json.dumps(call, sort_keys=True, ensure_ascii=False)


def ask(judge, client, user, effort):
    """One structured answer from the judge: (Verdict or None, input tokens, output tokens)."""
    provider, model = judge.split(":", 1)
    if provider == "anthropic":
        response = client.messages.parse(
            model=model,
            max_tokens=8000,
            system=SYSTEM,
            output_config={"effort": effort},
            messages=[{"role": "user", "content": user}],
            output_format=Verdict,
        )
        usage = (response.usage.input_tokens, response.usage.output_tokens)
        if response.stop_reason == "refusal":
            return None, *usage
        return response.parsed_output, *usage
    response = client.responses.parse(
        model=model,
        instructions=SYSTEM,
        input=user,
        reasoning={"effort": effort},
        store=False,
        text_format=Verdict,
    )
    return response.output_parsed, response.usage.input_tokens, response.usage.output_tokens


def client_for(judge):
    if judge.startswith("anthropic:"):
        return anthropic.Anthropic()
    import openai

    return openai.OpenAI()


def sample_ids(ids, cases, n, seed):
    """`n` case ids, half in each language, drawn with a fixed seed."""
    picked = []
    for lang in ("en", "es"):
        of = [i for i in ids if cases[i]["lang"] == lang]
        random.Random(f"{seed}:sample:{lang}").shuffle(of)
        picked += of[: n // 2]
    return sorted(picked)


def judge_case(judge, client, words, selection, now, distinct, seed, case_id, effort):
    order = list(distinct)
    random.Random(f"{seed}:{case_id}").shuffle(order)
    parts = [f"<said_at>{now}</said_at>", f"<words>{words}</words>"]
    if selection:
        parts.append(f"<selection>{selection}</selection>")
    for i, text in enumerate(order, 1):
        parts.append(f'<call number="{i}">\n{text}\n</call>')
    parts.append(f"Score all {len(order)} calls, one entry each, by number.")
    verdict, tin, tout = ask(judge, client, "\n\n".join(parts), effort)
    usage = (tin, tout)
    if verdict is None:
        return {}, usage
    by_number = {s.candidate: s for s in verdict.scores}
    return (
        {
            text: {"fields": by_number[i].fields, "accept": by_number[i].accept}
            for i, text in enumerate(order, 1)
            if i in by_number
        },
        usage,
    )


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--calls", required=True, type=Path)
    ap.add_argument("--cases", action="append", required=True, type=Path)
    ap.add_argument("--now", help="when the words were said; default: the bench's own, per line")
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("--run", type=int, default=1)
    ap.add_argument("--effort", default="low")
    ap.add_argument("--seed", default="1037")
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--limit", type=int)
    ap.add_argument("--judge", default="anthropic:claude-opus-5-5", choices=sorted(PRICES))
    ap.add_argument("--sample", type=int, help="judge only this many cases, half per language")
    args = ap.parse_args()

    cases = {}
    for path in args.cases:
        for c in json.loads(path.read_text())["commands"]:
            cases[c["id"]] = c
    rows = [json.loads(line) for line in args.calls.read_text().splitlines() if line.strip()]
    rows = [r for r in rows if r["run"] == args.run]
    # Only calls with the right tool: the bench already scores a wrong tool.
    right_tool = {"right", "wrong count", "wrong day"}
    by_case = collections.defaultdict(list)
    for r in rows:
        if r["verdict"] in right_tool and r.get("call") and "tool" in r["call"]:
            by_case[r["id"]].append(r)
    ids = sorted(by_case)[: args.limit] if args.limit else sorted(by_case)
    if args.sample:
        ids = sample_ids(ids, cases, args.sample, args.seed)

    client = client_for(args.judge)
    scored, tin, tout = {}, 0, 0

    def work(case_id):
        distinct = sorted({canonical(r["call"]) for r in by_case[case_id]})
        c = cases[case_id]
        return case_id, judge_case(
            args.judge, client, c["text"], c.get("selection"), args.now or by_case[case_id][0].get("now"),
            distinct, args.seed, case_id,
            args.effort,
        )

    with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
        for case_id, (got, (a, b)) in pool.map(work, ids):
            scored[case_id] = got
            tin, tout = tin + a, tout + b

    per_setup = collections.defaultdict(lambda: {"fields": [], "accept": [], "unjudged": 0})
    for case_id in ids:
        for r in by_case[case_id]:
            s = scored.get(case_id, {}).get(canonical(r["call"]))
            slot = per_setup[r["setup"]]
            if s is None:
                slot["unjudged"] += 1
                continue
            slot["fields"].append(s["fields"])
            slot["accept"].append(s["accept"])
    summary = {}
    for setup, slot in sorted(per_setup.items()):
        n = len(slot["accept"])
        summary[setup] = {
            "judged": n,
            "unjudged": slot["unjudged"],
            "fields_mean": round(statistics.mean(slot["fields"]), 2) if n else None,
            "accepted": sum(slot["accept"]),
        }
        print(
            f"{setup:<70} judged {n:>3}  fields {summary[setup]['fields_mean']}  "
            f"accepted {summary[setup]['accepted']}/{n}"
        )
    price_in, price_out = PRICES[args.judge]
    cost = tin / 1e6 * price_in + tout / 1e6 * price_out
    print(f"judge tokens {tin} in, {tout} out: USD {cost:.2f}")
    # Scores by case id and setup only: no words, no fields.
    per_case = {
        case_id: {
            r["setup"]: scored.get(case_id, {}).get(canonical(r["call"])) for r in by_case[case_id]
        }
        for case_id in ids
    }
    args.out.write_text(
        json.dumps(
            {"judge": args.judge, "summary": summary, "cases": per_case, "usd": round(cost, 2)},
            indent=1,
        )
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
