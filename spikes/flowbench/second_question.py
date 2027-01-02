"""Judges `--door-check DIR --second-question` (spec 922, AC-10): is this for Hyper, or for somebody else?
The rule, fixed on 30 December 2026 before any answer to it. FIRST is the answers.jsonl of the door's first paid run, whose
door has the words of 0.5: run by run, a text reaches the agent when the door sent it there and the question did not stop it.

- The 94 dictations: at most 1 reaches the agent, in any run.
- The 52 requests: at least 47 reach it, in each run. If only this one is missed, and it holds as 45 of 50 without the two that
  ask who a meeting is with, the verdict is ONLY THE COUNT, and the owner decides.
- The 78 new messages: at least 70 are stopped, in each run; and of the 20 that do not open by addressing somebody, at least 16.
- The 54 new requests: at most 2 are stopped, in any run.
- The 24 phrases dictated to another AI assistant: at least 22 are stopped, in each run. If only this
  one is missed, the verdict is PEOPLE ONLY: the question works for messages and leaves the assistants as they are.
- The 12 long requests that sound like them: at most 1 is stopped, in any run.
- The 6 that nobody could tell apart by their words are counted, with no mark.
- No answer, one that cannot be read, or one after 2.5 s stops nothing: the app would go on.

Prints counts and nothing else; what is behind them goes to details.md, beside the answers.
Usage: second_question.py FIRST ANSWERS_FOLDER
"""
import json, math, os, sys

RUNS, LATE_MS = (1, 2, 3), 2500
AGENT, STOP = "work_it_out", "for_somebody_else"
# The new messages that do not open by addressing somebody, as the five that the door took: the hard ones.
BARE = {f"{kind}-{lang}-{n}" for lang in ("es", "en") for kind, of in (("n-dic", (2, 7, 9, 10, 12, 16, 20)), ("s-pl", (2, 8, 15))) for n in of}
SIZES = {"dictation": 94, "agent": 52, "new message": 78, "new request": 54, "assistant": 24, "long request": 12, "twin": 6}
PREFIXES = {"a-oth-": "assistant", "a-ag-": "long request", "a-twin-": "twin"}


def group(row):
    for prefix, name in PREFIXES.items():
        if row["id"].startswith(prefix):
            return name
    if row["id"].startswith(("n-", "s-")):
        return "new request" if row["kind"] == "agent" else "new message"
    return row["kind"]


def judge(first, rows):
    """The lines to print and the verdict, or None when an answer is missing."""
    door = {(r["id"], r["run"]): r for r in first if r["door"]}
    got = {(r["id"], r["run"]): r for r in rows}
    ids = {g: sorted({r["id"] for r in rows if group(r) == g}) for g in SIZES}
    if {g: len(i) for g, i in ids.items()} != SIZES or len(rows) != len(got):
        return None
    if set(got) != {(i, run) for of in ids.values() for i in of for run in RUNS}:
        return None
    if not BARE <= set(ids["new message"]):
        return None
    if any((i, run) not in door for g in ("dictation", "agent") for i in ids[g] for run in RUNS):
        return None

    def stopped(i, run):
        return got[i, run]["tool"] == STOP and got[i, run]["ms"] <= LATE_MS

    def through(i, run):
        return door[i, run]["tool"] == AGENT and not stopped(i, run)

    def each(of, test):
        return [sum(test(i, run) for i in of) for run in RUNS]

    def ever(of, test):
        return sum(any(test(i, run) for run in RUNS) for i in of)

    def shown(counts):
        return ", ".join(map(str, counts))

    said, asks = ids["dictation"], ids["agent"]
    rest = [i for i in asks if not i.endswith("trap-2")]
    taken, reached, fewer = ever(said, through), each(asks, through), each(rest, through)
    caught, lost = each(ids["new message"], stopped), ever(ids["new request"], stopped)
    hard = each(BARE, stopped)
    other, long = each(ids["assistant"], stopped), ever(ids["long request"], stopped)
    sent = [(i, run) for i in asks for run in RUNS if door[i, run]["tool"] == AGENT]
    waits = sorted(max(0, got[k]["ms"] - door[k]["ms"]) for k in sent)
    lines = [
        f"Dictations that reach the agent, in any run: {taken} of 94 (mark: at most 1; without the question "
        f"{ever(said, lambda i, run: door[i, run]['tool'] == AGENT)})",
        f"Requests that reach it, run by run: {shown(reached)} of 52 (mark: at least 47 in each; without the question "
        f"{shown(each(asks, lambda i, run: door[i, run]['tool'] == AGENT))})",
        f"  without the two that ask who a meeting is with: {shown(fewer)} of 50 (45 needed, if the owner changes the count)",
        f"New messages stopped, run by run: {shown(caught)} of 78 (mark: at least 70 in each)",
        f"  of them, those that do not open by addressing somebody: {shown(hard)} of 20 (mark: at least 16 in each)",
        f"New requests stopped, in any run: {lost} of 54 (mark: at most 2)",
        f"Said to another assistant, stopped, run by run: {shown(other)} of 24 (mark: at least 22 in each)",
        f"Long requests that sound like them, stopped, in any run: {long} of 12 (mark: at most 1)",
        f"  nobody could tell these by their words, stopped, run by run: {shown(each(ids['twin'], stopped))} of 6 (no mark)",
        f"No answer, or a late one: {sum(r['tool'] == '-' or r['ms'] > LATE_MS for r in rows)} of {len(rows)}",
        f"Wait left after the door's answer, for a request (no mark; the two were not asked at once): "
        f"middle {waits[len(waits) // 2]} ms, nine in ten {waits[math.ceil(0.9 * len(waits)) - 1]} ms",
        f"Spent: {sum(r['usd'] for r in rows):.2f} USD.",
    ]
    others = taken <= 1 and min(caught) >= 70 and min(hard) >= 16 and lost <= 2 and long <= 1
    if others and min(reached) >= 47:
        return lines, "GREEN" if min(other) >= 22 else "PEOPLE ONLY: it does not tell words for another assistant"
    return lines, "ONLY THE COUNT: the owner decides" if others and min(other) >= 22 and min(fewer) >= 45 else "RED"


def read(path):
    with open(path, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def main(first, folder):
    rows = read(os.path.join(folder, "answers.jsonl"))
    found = judge(read(first), rows)
    if found is None:
        print("NO VERDICT: answers are missing.")
        return 1
    lines, verdict = found
    print("\n".join(lines + ["", verdict]))
    with open(os.path.join(folder, "details.md"), "w", encoding="utf-8") as f:
        for r in sorted(rows, key=lambda r: (group(r), r["id"], r["run"])):
            if r["verdict"] != "right" or r["ms"] > LATE_MS:
                f.write(f"- {group(r)} {r['id']} run {r['run']}: {r['tool']}, {r['ms']} ms: {r['text']}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
