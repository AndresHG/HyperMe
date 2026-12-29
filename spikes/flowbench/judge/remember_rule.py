"""The decision rule of specs/12-knowledge-base/remember-or-todo.md ("How it is judged") over the calls
of one `flowbench --split ... --remember` run. No model, no key, no network.

usage: remember_rule.py <split.jsonl> <remember.json> [<other case file>...] [--runs 3]
       remember_rule.py --self-test

A is the commands of today, C the rule as built, and B is C without R-134: the tool the model itself
chose, read from the same calls. Only the cases marked `judge` count for rules 1 to 3; those marked
`tune`, the judging half of an earlier run among them, are printed apart.

With no other case file rule 4 is left out: a run of the "remember" cases alone does not measure it. Rule 5
is of the third judging half (remember-3.json), where `ahead` marks the facts with a day still to come.
"""
import json
import sys
from math import comb
from statistics import median

FACT, TO_DO = "remember", "add_tasks"
COMMANDS_LEFT_ALONE = {"just_dictation", "-"}


def tools(rows, arm):
    """{case: [tool per run]} for an arm; B is what C's model called."""
    out = {}
    for r in rows:
        if r["option"] == ("A" if arm == "A" else "C"):
            raw = (r["call"] or {}).get("tool") if arm == "B" else None
            out.setdefault(r["id"], []).append(raw or r["tool"])
    return out


def right(rows, arm):
    """{(case, run): right or not}. In B a fact the rule made a to-do is a fact."""
    out = {}
    for r in rows:
        if r["option"] == ("A" if arm == "A" else "C"):
            moved = arm == "B" and (r["call"] or {}).get("tool") == FACT and r["tool"] != FACT
            out[r["id"], r["run"]] = r["verdict"] == "right" and not moved
    return out


def paired(a, b):
    """McNemar, exact, two-sided: right only in a, only in b, p."""
    only_a = sum(a[k] and not b[k] for k in a)
    only_b = sum(b[k] and not a[k] for k in a)
    n = only_a + only_b
    tail = sum(comb(n, i) for i in range(min(only_a, only_b) + 1)) / 2**n
    return only_a, only_b, min(1.0, 2 * tail)


def judge(rows, cases, other, runs, arm, part="judge"):
    """[(rule, passed, why)] for arm B or C."""
    x, a = tools(rows, arm), tools(rows, "A")
    group = lambda *names: [c["id"] for c in cases if c["part"] == part and c["group"] in names]
    lost = [i for i in group("do", "owed") if FACT in x[i]]
    facts = [i for i in group("fact") if 2 * x[i].count(TO_DO) > runs]
    moved = [i for i in group("today") if set(a[i]) == {TO_DO} and set(x[i]) != {TO_DO}]
    woken = [
        i
        for i in group("words")
        if set(a[i]) <= COMMANDS_LEFT_ALONE and not set(x[i]) <= COMMANDS_LEFT_ALONE
    ]
    out = [
        ("1. no to-do ends as a fact in any run", not lost, lost),
        ("2. at most 2 facts end as to-dos in most runs", len(facts) <= 2, facts),
        ("3. no 'remind me' moves, no mention wakes a command", not moved + woken, moved + woken),
    ]
    ahead = {c["id"] for c in cases if c.get("ahead")}
    if ahead:
        early = [i for i in group("fact") if i in ahead and TO_DO in x[i]]
        rule = "5. at most 1 fact with a future day ends as a to-do in any run"
        out.append((rule, len(early) <= 1, early))
    if not other:
        return out
    was, now = right(rows, "A"), right(rows, arm)
    was = {k: v for k, v in was.items() if k[0] in other}
    now = {k: v for k, v in now.items() if k[0] in other}
    share = lambda d: 100 * sum(d.values()) / len(d)
    ms = lambda o: median(r["total_ms"] for r in rows if r["option"] == o and r["id"] in other)
    only_a, only_x, p = paired(was, now)
    slower = 100 * (ms("C") / ms("A") - 1)
    why = f"{share(was):.1f} % to {share(now):.1f} % right; only A {only_a}, only {arm} {only_x}, "
    why += f"p = {p:.2f}; middle time {ms('A')} to {ms('C')} ms ({slower:+.1f} %)"
    # In asks, so that one point exactly is not lost to a rounding.
    good = 100 * (sum(was.values()) - sum(now.values())) <= len(was) and slower <= 5
    out.append(("4. the other cases: at most 1 point and 5 % of time worse", good, why))
    return out


def report(rows, cases, other, runs):
    known = {c["id"] for c in cases} | other
    asked = {o: {(r["id"], r["run"]) for r in rows if r["option"] == o} for o in "AC"}
    whole = {(i, n) for i in known for n in range(1, runs + 1)}
    failed = sum(r["verdict"] in ("failed", "too long") for r in rows)
    if asked["A"] != whole or asked["C"] != whole or failed:
        missing = 2 * len(whole) - len(asked["A"] & whole) - len(asked["C"] & whole)
        print(f"No verdict: {missing} asks are missing and {failed} failed. Run it again.")
        return None
    print("| Half | Group | Language | Arm | Asks | To-do | Fact | Other |\n" + "| --- " * 8 + "|")
    for key in sorted({(c["part"], c["group"], c["lang"]) for c in cases}):
        ids = [c["id"] for c in cases if (c["part"], c["group"], c["lang"]) == key]
        for arm in "ABC":
            got = [t for i in ids for t in tools(rows, arm)[i]]
            to_do, fact = got.count(TO_DO), got.count(FACT)
            cells = [*key, arm, len(got), to_do, fact, len(got) - to_do - fact]
            print("| " + " | ".join(map(str, cells)) + " |")
    passed = {}
    for part in ("tune", "judge"):
        if not any(c["part"] == part for c in cases):
            continue
        for arm in "BC":
            rules = judge(rows, cases, other, runs, arm, part)
            print(f"\n{arm}, {part} half:")
            for rule, good, why in rules:
                print(f"- {'pass' if good else 'FAIL'}: {rule}" + (f": {why}" if why else ""))
            if part == "judge":
                passed[arm] = all(good for _, good, _ in rules)
    taken = "B" if passed["B"] else "C" if passed["C"] else None
    if not other:
        print("\nRule 4, the other commands, was not measured in this run.")
    print(f"\nTaken: {taken or 'neither: change the words and write a new judging half'}")
    return taken


def self_test():
    groups = [("do", TO_DO), ("owed", TO_DO), ("today", TO_DO), ("words", "just_dictation")]
    groups += [("fact", FACT)] * 3
    cases = [
        {"id": f"{part}{n}", "lang": "en", "part": part, "group": g, "expect": e}
        for part in ("tune", "judge")
        for n, (g, e) in enumerate(groups)
    ]

    def run(change=lambda row: None, others=100):
        rows = []
        for n in (1, 2, 3):
            for c in cases + [{"id": f"o{i}", "expect": TO_DO} for i in range(others)]:
                for option in "AC":
                    # Without the tool a fact is a to-do.
                    tool = TO_DO if option == "A" and c["expect"] == FACT else c["expect"]
                    row = {"id": c["id"], "run": n, "option": option, "tool": tool, "total_ms": 100}
                    row |= {"call": {"tool": tool}, "verdict": "right"}
                    change(row)
                    rows.append(row)
        return report(rows, cases, {f"o{i}" for i in range(others)}, 3)

    def on(ids, only_run=None, **new):
        def change(row):
            if row["option"] == "C" and row["id"] in ids and only_run in (None, row["run"]):
                row |= new

        return change

    raw_fact = {"call": {"tool": FACT}}
    assert run() == "B"
    assert run(on(["judge1"], 1, **raw_fact)) == "C", "R-134 is needed once"
    assert run(on(["judge1"], 1, tool=FACT, **raw_fact)) is None, "one to-do lost, once"
    assert run(on(["tune1"], tool=FACT, **raw_fact)) == "B", "the tuning half does not count"
    as_to_do = {"tool": TO_DO, "call": {"tool": TO_DO}}
    assert run(on(["judge4", "judge5"], **as_to_do)) == "B", "two facts may move"
    assert run(on(["judge4", "judge5", "judge6"], **as_to_do)) is None, "three may not"
    assert run(on(["judge4", "judge5", "judge6"], 1, **as_to_do)) == "B", "nor in most runs"
    assert run(on(["judge2"], 1, tool=FACT, **raw_fact)) is None, "remind me moved"
    assert run(on(["judge3"], 1, **as_to_do)) is None, "a mention became a command"
    assert run(on(["o1"], verdict="wrong tool")) == "B", "one point under"
    assert run(on(["o1", "o2"], verdict="wrong tool")) is None, "two points under"
    assert run(on([f"o{i}" for i in range(100)], total_ms=106)) is None, "slower"
    assert run(on(["o1"], 1, verdict="failed")) is None, "not a whole run"

    # The third half: no other commands, and two facts with a day ahead.
    cases = [c for c in cases if c["part"] == "judge"]
    for c in cases[4:6]:
        c["ahead"] = True
    assert run(others=0) == "B"
    assert run(on(["judge4", "judge6"], **as_to_do), 0) == "B", "one with a day ahead may move"
    assert run(on(["judge4", "judge5"], 1, **as_to_do), 0) is None, "two may not, even once"
    assert run(on(["judge1"], 1, tool=FACT, **raw_fact), 0) is None, "one to-do lost, once"
    print("\nself-test passed")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["--self-test"]:
        self_test()
        sys.exit()
    runs = int(args.pop(args.index("--runs") + 1)) if "--runs" in args else 3
    calls, remember, *others = [a for a in args if a != "--runs"]
    load = lambda path: json.load(open(path))["commands"]
    lines = [json.loads(line) for line in open(calls) if line.strip()]
    report(lines, load(remember), {c["id"] for f in others for c in load(f)}, runs)
