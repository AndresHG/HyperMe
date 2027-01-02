"""Judges `--door-check DIR --real FILE` (spec 922, AC-10): the owner's own words, or door-new.json. The rule,
fixed on 30 December 2026 before any answer; the two marks of what the agent takes of the orders (1 then) and of the texts for
somebody else (2 then) are since 31 December 2026 what the owner accepted (spec 922, D-9). Each text is compared with itself, three times with the door and three without:

- Plain dictations: the agent takes at most 1, in any run; and at most 1 becomes a command only with the
  door (2 or 3 runs with it, none without). A command is any tool but the agent and `just_dictation`.
- Orders said to Hyper, all for a ready command: the agent takes at most 2, in any run; and at most 1 is
  lost with the door (right in the 3 runs without it, and in 1 or none with it).
- Requests that need the agent (door-new.json): it takes at least nine in ten, in the worst run.
- Texts that ask something of somebody else: the agent takes at most 7, in any run. Where the rest went is counted.
- A call the app cannot run is a wrong command. A run with no answer counts neither way: if reading it the hard way would miss a mark, there is no verdict.

Prints totals and nothing else: no text, no id. What is behind them goes to details.md, beside the answers.
Usage: door_real.py SET ANSWERS_FOLDER
"""
import collections, json, math, os, sys

RUNS, MARK, ORDERS_MARK, ASKS_MARK = 3, 1, 2, 7
AGENT, WORDS, NONE = "work_it_out", "just_dictation", "-"


def judge(cases, rows):
    """The lines to print and the verdict, or None when an answer is missing."""
    got = {(r["id"], r["door"], r["run"]): r for r in rows}
    wanted = {(c["id"], door, run) for c in cases for door in (True, False) for run in range(1, RUNS + 1)}
    if len(rows) != len(got) or set(got) != wanted:
        return None

    def silent(r):
        return r["tool"] == NONE and r["verdict"] != "invalid call"

    def of(group):
        return [c["id"] for c in cases if c["group"] == group]

    def count(i, door, test):
        """In how many runs it is so, for sure and at most."""
        runs = [got[i, door, run] for run in range(1, RUNS + 1)]
        sure = sum(not silent(r) and test(r) for r in runs)
        return sure, sure + sum(map(silent, runs))

    def agent(r):
        return r["tool"] == AGENT

    def command(r):
        return r["tool"] not in (AGENT, WORDS)

    def wrong(r):
        return r["verdict"] != "right"

    def brought(i, bad, hard):
        """`bad` in 2 runs or more with the door and in none without."""
        with_door, without = count(i, True, bad), count(i, False, bad)
        return with_door[hard] >= 2 and without[not hard] == 0

    lines, sure, hard = [], [], []

    def mark(name, ids, test, most=MARK):
        n = [sum(test(i, h) for i in ids) for h in (False, True)]
        sure.append(n[0] > most)
        hard.append(n[1] > most)
        more = f", or {n[1]} if every missing answer were one" if n[1] != n[0] else ""
        lines.append(f"- {name}: {n[0]} (mark: at most {most}){more}")

    def tools(ids):
        for door in (True, False):
            found = collections.Counter(got[i, door, run]["tool"] for i in ids for run in range(1, RUNS + 1))
            lines.append(f"- {'with' if door else 'without'} the door, of {RUNS * len(ids)} answers: "
                         + ", ".join(f"{t} {n}" for t, n in sorted(found.items(), key=lambda x: (-x[1], x[0]))))

    for group, name, bad, line, most in (
        ("plain", "Plain dictations", command, "Became a command only with the door", MARK),
        ("order", "Orders said to Hyper", wrong, "Lost with the door", ORDERS_MARK),
    ):
        ids = of(group)
        if not ids:
            continue
        lines.append(f"\n{name}: {len(ids)}")
        mark("The agent took, in any run", ids, lambda i, h: count(i, True, agent)[h] > 0, most)
        mark(line, ids, lambda i, h: brought(i, bad, h))
        spared = sum(count(i, False, bad)[0] >= 2 and count(i, True, bad)[1] == 0 for i in ids)
        lines.append(f"- The other way round (no mark): {spared}")
        ever = [sum(count(i, door, bad)[0] > 0 for i in ids) for door in (True, False)]
        lines.append(f"- {'A command' if group == 'plain' else 'Wrong'} in any run (no mark): {ever[0]} with the door, {ever[1]} without")
        tools(ids)
    if ids := of("agent"):
        need = math.ceil(0.9 * len(ids))
        runs = [[got[i, True, run] for i in ids] for run in range(1, RUNS + 1)]
        reached = [sum(map(agent, r)) for r in runs]
        most = min(n + sum(map(silent, r)) for n, r in zip(reached, runs))
        sure.append(most < need)
        hard.append(min(reached) < need)
        lines.append(f"\nRequests that need the agent: {len(ids)}")
        lines.append(f"- It took, run by run: {', '.join(map(str, reached))} (mark: at least {need} in each)")
        tools(ids)
    if ids := of("asks"):
        lines.append(f"\nTexts that ask something of somebody else: {len(ids)}")
        mark("The agent took, in any run", ids, lambda i, h: count(i, True, agent)[h] > 0, ASKS_MARK)
        tools(ids)
    lines.append(f"\nSpent: {sum(r['usd'] for r in rows):.2f} USD.")
    return lines, "RED" if any(sure) else "NO VERDICT: missing answers could change it" if any(hard) else "GREEN"


def main(texts, folder):
    with open(texts, encoding="utf-8") as f:
        cases = json.load(f)["commands"]
    with open(os.path.join(folder, "answers.jsonl"), encoding="utf-8") as f:
        rows = [json.loads(line) for line in f if line.strip()]
    found = judge(cases, rows)
    if found is None:
        print("NO VERDICT: answers are missing.")
        return 1
    lines, verdict = found
    print("\n".join(lines + ["", verdict]))
    group = {c["id"]: c["group"] for c in cases}
    with open(os.path.join(folder, "details.md"), "w", encoding="utf-8") as f:
        for r in sorted(rows, key=lambda r: (group[r["id"]], r["id"], r["door"], r["run"])):
            if r["verdict"] != "right":
                f.write(f"- {group[r['id']]} {r['id']} door={r['door']} run={r['run']}: {r['tool']}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
