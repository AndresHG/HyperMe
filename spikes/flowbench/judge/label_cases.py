"""Second labels for the bench's command cases (issue #1037, 18 December 2026).

Each case in the bench's case files names the tool the app should end at (`expect`), written by
hand. This asks a model, blind to that label, which tools a careful person would accept for the
words, so the hand labels are checked before any model is scored on them. Opus 5.5 labels every
case; a judge of another family (``--judge openai:gpt-6.2-sol``) labels a seeded sample, so the
two can be compared. Prints counts and the ids where a label disagrees with the hand label; the
words stay in the case files, which are synthetic (never anyone's words).

    python label_cases.py --cases ../commands.json --cases ../wide.json --out ../target/labels.json
    python label_cases.py --cases ../thread.json --in-mail --out ../target/labels-thread.json

Needs the ``anthropic`` package, and ``openai`` for an OpenAI labeller.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import json
import sys
from pathlib import Path

from pydantic import BaseModel

from fields_judge import PRICES, client_for, sample_ids

TOOLS = {
    "add_tasks": "add one or more tasks or reminders to the person's to-do list",
    "finish_task": "mark an open task done, or drop it",
    "update_task": "change an open task: move it, rename it, set its due or what it waits for",
    "create_ticket": "create an issue in the person's tracker (GitHub is connected)",
    "create_event": "put an event or meeting on the person's calendar",
    "summarize_mail": "summarize one email thread, named by sender or topic",
    "answer": "answer a question: general, or about the person's list or day",
    "today": "show the person's day: today's list and calendar",
    "just_dictation": "not a command: the words are text to paste where the person is typing",
}
DRAFT = {"draft_reply": "write a reply draft to the email this chat is about, or rework the "
         "last draft"}

SYSTEM = """You label what a voice assistant should do with spoken words. The person spoke to \
their desktop assistant, in English or Spanish; the words are a transcript. The assistant can \
call one of the tools listed, or treat the words as dictation (text to paste). Name every tool \
a careful person would accept as right for these words, the most fitting first. Mark the case \
ambiguous when careful people would disagree."""


class Label(BaseModel):
    tools: list[str]
    ambiguous: bool


def user_text(case, tools):
    lines = [f"- {name}: {what}" for name, what in tools.items()]
    parts = ["Tools:\n" + "\n".join(lines), f"<words>{case['text']}</words>"]
    if case.get("selection"):
        parts.append(f"<selection>{case['selection']}</selection>")
    return "\n\n".join(parts)


def ask(judge, client, user, effort):
    provider, model = judge.split(":", 1)
    if provider == "anthropic":
        r = client.messages.parse(
            model=model,
            max_tokens=4000,
            system=SYSTEM,
            output_config={"effort": effort},
            messages=[{"role": "user", "content": user}],
            output_format=Label,
        )
        return r.parsed_output, r.usage.input_tokens, r.usage.output_tokens
    r = client.responses.parse(
        model=model,
        instructions=SYSTEM,
        input=user,
        reasoning={"effort": effort},
        store=False,
        text_format=Label,
    )
    return r.output_parsed, r.usage.input_tokens, r.usage.output_tokens


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--cases", action="append", required=True, type=Path)
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("--judge", default="anthropic:claude-opus-5-5", choices=sorted(PRICES))
    ap.add_argument("--in-mail", action="store_true", help="the words are said in a mail thread")
    ap.add_argument("--effort", default="low")
    ap.add_argument("--sample", type=int)
    ap.add_argument("--seed", default="1037")
    ap.add_argument("--workers", type=int, default=6)
    args = ap.parse_args()

    cases = {}
    for path in args.cases:
        for c in json.loads(path.read_text())["commands"]:
            cases[c["id"]] = c
    ids = sorted(cases)
    if args.sample:
        ids = sample_ids(ids, cases, args.sample, args.seed)
    tools = {**TOOLS, **(DRAFT if args.in_mail else {})}
    client = client_for(args.judge)

    def work(case_id):
        return case_id, ask(args.judge, client, user_text(cases[case_id], tools), args.effort)

    labels, tin, tout = {}, 0, 0
    with concurrent.futures.ThreadPoolExecutor(args.workers) as pool:
        for case_id, (label, a, b) in pool.map(work, ids):
            tin, tout = tin + a, tout + b
            labels[case_id] = None if label is None else label.model_dump()

    agree, differ = 0, []
    for case_id in ids:
        hand = cases[case_id]["expect"]
        hand = [hand] if isinstance(hand, str) else hand
        got = labels[case_id]
        # Agreement: the model's first tool is one the hand label accepts.
        if got and got["tools"] and got["tools"][0] in hand:
            agree += 1
        else:
            differ.append(case_id)
    price_in, price_out = PRICES[args.judge]
    cost = tin / 1e6 * price_in + tout / 1e6 * price_out
    print(f"{args.judge}: {agree}/{len(ids)} first choices within the hand label; USD {cost:.2f}")
    for case_id in differ:
        print(f"  differs: {case_id}")
    args.out.write_text(
        json.dumps({"judge": args.judge, "labels": labels, "differ": differ,
                    "usd": round(cost, 2)}, indent=1)
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
