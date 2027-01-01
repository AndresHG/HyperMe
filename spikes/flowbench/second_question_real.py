"""Judges `--door-check DIR --second-question --real SET` (spec 922, AC-10): the second question over the owner's own texts.
The rule, fixed on 30 December 2026 before any answer to it. DOOR is the answers.jsonl of the diagnosis, whose door has the
words of 0.5: run by run, a text reaches the agent when the door sent it there and the question did not stop it.

- The 38 that ask something of somebody else: at most 2 reach the agent, in any run.
- The 37 orders said to Hyper: the question reads at most 1 as somebody else's, in any run, wherever the door sent it.
- The 45 plain dictations are counted, with no mark.
- No answer, one that cannot be read, or one after 2.5 s stops nothing: the app would go on.
- A run where the door gave no answer is not known: if counting it as the agent's would miss the first mark, there is no verdict.

GREEN allows the owner to choose the question, and passes nothing else. Prints totals and nothing else: no text, no id.
Usage: second_question_real.py SET DOOR ANSWERS_FOLDER
"""
import json, os, sys

RUNS, LATE_MS = (1, 2, 3), 2500
AGENT, STOP, NONE = "work_it_out", "for_somebody_else", "-"
SIZES = {"asks": 38, "order": 37, "plain": 45}


def judge(cases, first, rows):
    """The lines to print and the verdict, or None when an answer is missing."""
    door = {(r["id"], r["run"]): r for r in first if r["door"]}
    got = {(r["id"], r["run"]): r for r in rows}
    ids = {g: [c["id"] for c in cases if c["group"] == g] for g in SIZES}
    wanted = {(c["id"], run) for c in cases for run in RUNS}
    if {g: len(i) for g, i in ids.items()} != SIZES or len(cases) != sum(SIZES.values()):
        return None
    if len(rows) != len(got) or set(got) != wanted or set(door) != wanted:
        return None

    def stopped(i, run):
        return got[i, run]["tool"] == STOP and got[i, run]["ms"] <= LATE_MS

    def agent(i, run):
        return door[i, run]["tool"] == AGENT

    def unknown(i, run):
        return door[i, run]["tool"] == NONE and door[i, run]["verdict"] != "invalid call"

    def ever(of, test):
        return sum(any(test(i, run) for run in RUNS) for i in ids[of])

    def answers(of, test):
        return sum(test(i, run) for i in ids[of] for run in RUNS)

    def through(i, run):
        return agent(i, run) and not stopped(i, run)

    left = ever("asks", through)
    worst = ever("asks", lambda i, run: (agent(i, run) or unknown(i, run)) and not stopped(i, run))
    lost = ever("order", stopped)
    more = f", or {worst} if every answer the door did not give were the agent" if worst != left else ""
    lines = [
        "Texts that ask something of somebody else: 38",
        f"- Still reach the agent, in any run: {left} (mark: at most 2; without the question {ever('asks', agent)}){more}",
        f"- Of {answers('asks', agent)} answers where the agent took one, the question stopped {answers('asks', lambda i, run: agent(i, run) and stopped(i, run))}",
        f"- Of all 114 answers, the question stopped {answers('asks', stopped)} (no mark)",
        "Orders said to Hyper: 37",
        f"- The question read as somebody else's, in any run: {lost} (mark: at most 1)",
        "Plain dictations: 45",
        f"- Still reach the agent, in any run: {ever('plain', through)} (no mark; without the question {ever('plain', agent)})",
        f"- Of all 135 answers, the question stopped {answers('plain', stopped)} (no mark)",
        f"No answer, or a late one: {sum(r['tool'] == NONE or r['ms'] > LATE_MS for r in rows)} of {len(rows)}",
        f"Spent: {sum(r['usd'] for r in rows):.2f} USD.",
    ]
    if left > 2 or lost > 1:
        return lines, "RED"
    return lines, "NO VERDICT: missing answers could change it" if worst > 2 else "GREEN"


def read(path):
    with open(path, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def main(texts, first, folder):
    with open(texts, encoding="utf-8") as f:
        cases = json.load(f)["commands"]
    found = judge(cases, read(first), read(os.path.join(folder, "answers.jsonl")))
    if found is None:
        print("NO VERDICT: answers are missing.")
        return 1
    lines, verdict = found
    print("\n".join(lines + ["", verdict]))
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
