#!/usr/bin/env python3
"""The second paid run: GPT-6 Luna alone, on invented meetings only (docs/research/2026-12-22-knowledge-base/models.md, section 10).
Everything about money, provider, key and texts is compare.py's; this file says what is asked.

  second.py check | ready | run (through run.sh second) | report

1. Four new long meetings, three times, as in the first run: is Luna as good as Sonnet?
2. The first four, three times, their parts sent at the same time and then one request that takes out what a later part changed:
   is a meeting ready within 60 seconds, and are facts lost?"""
import json, os, statistics, sys, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import compare
pilot = compare.pilot

LUNA = "openai/gpt-6-luna"
NEW, OLD = [f"L{i}" for i in range(5, 9)], [f"L{i}" for i in range(1, 5)]
A_MEETING = 0.012  # USD, what the first run paid for one


class Asked:
    """Stands in for the model: keeps what the pilot asks, and answers with what it was given."""

    def __init__(self, answers=None):
        self.asked, self.answers = [], answers

    def ask(self, *request):
        self.asked.append(request)
        return self.answers[len(self.asked) - 1] if self.answers else None


def together(remote, source):
    """Returns the notes, the parts lost, and the seconds until the parts and until everything was there (None when an answer was kept from before)."""
    first = Asked(); pilot.extract(first, source, pilot.Book())  # no answers, so no part hears of another
    n = len(first.asked)
    fresh, t0 = not any((remote(0).d).glob("[0-9]*.json")), time.monotonic()
    with ThreadPoolExecutor(n) as pool:
        answers = list(pool.map(lambda k: remote(k).ask(*first.asked[k]), range(n)))
    t1 = time.monotonic()
    book = pilot.Book()
    lost = pilot.extract(Asked([a and {**a, "facts": [{**f, "replaces": []} for f in a["facts"]]} for a in answers]), source, book)
    before = book.data()
    ended = remote(n).ask(compare.CHANGES_PROMPT, compare.changes_request(before), compare.CHANGES_SCHEMA) if before["facts"] else {"ended": []}
    after = compare.without_ended(before, ended or {"ended": []})
    return before, after, lost + (ended is None), (t1 - t0, time.monotonic() - t0) if fresh else None


def run(key, fake=None, say=lambda t: print(time.strftime("%H:%M"), t, flush=True)):
    if not fake:
        compare.only_open([LUNA])
    sources, ledger = compare.texts(), compare.Ledger(compare.OUT / "spend.jsonl")

    def parts_together(r):
        for t in OLD:
            def remote(k):
                one = compare.Remote(key, ledger, LUNA, f"together-{r}", t, fake); one.n = k
                return one
            done = remote(0).d / "book.json"
            if done.exists():
                continue
            before, after, lost, took = together(remote, sources[t])
            pilot.write(done.with_name("before.json"), before)
            pilot.write(done, {**after, "lost_parts": lost, "seconds": took})
        say(f"parts together: run {r} done. Counted for all so far: USD {ledger.total():.2f}")

    with pilot.only_one(compare.OUT):
        for r in (1, 2, 3):
            how = compare.line(key, ledger, LUNA, [(r, NEW)], sources, fake, say)
            if how == "done":
                try:
                    parts_together(r)
                except pilot.Stop as e:
                    say(f"stopped, {e}")
                    how = "later" if isinstance(e, compare.Later) else "limit" if isinstance(e, compare.Limit) else "stopped"
            if how != "done":
                break
    return {LUNA: how}


def check():
    compare.texts()
    print(f"Luna reads four new meetings and four old ones, three times each: 24 meetings of about USD {A_MEETING}, about USD {24 * A_MEETING:.2f} in all, "
          f"in about 45 minutes. It stops before any request that could pass USD {compare.LIMIT_USD:.2f}.")


def report():
    rows = [json.loads(l) for l in (compare.OUT / "calls.jsonl").read_text().splitlines()] if (compare.OUT / "calls.jsonl").exists() else []
    print("| Run | Meetings | Facts | Parts lost | Unusable | USD a meeting | Seconds a meeting: median, slowest |\n|" + " --- |" * 7)
    for d in sorted((compare.OUT / "runs" / LUNA.replace("/", "_")).glob("*")):
        books = {p.parent.name: json.loads(p.read_text()) for p in d.glob("*/book.json")}
        mine = [r for r in rows if str(r["run"]) == d.name and r["text"] in books and "attempt" in r]
        if not books:
            continue
        s = [b["seconds"][1] for b in books.values() if b.get("seconds")] if d.name.startswith("together") else [sum(r["total"] for r in mine if r["text"] == t) for t in books]
        print(f"| {d.name} | {len(books)} | {sum(len(b['facts']) for b in books.values())} | {sum(b['lost_parts'] for b in books.values())} | {sum(r['how'] != 'good' for r in mine)} | "
              f"{sum(r.get('usd') or 0 for r in mine) / len(books):.4f} | {f'{statistics.median(s):.0f}, {max(s):.0f}' if s else '-'} |")
    print(f"Counted against the limit: USD {compare.Ledger(compare.OUT / 'spend.jsonl').total():.3f}")


def settle():
    """Points compare.py at this run's own texts, folder, limit and work."""
    compare.HERE, compare.OUT, compare.LIMIT_USD = Path(__file__).resolve().parent / "second", Path.home() / ".hyperme-kb-models-2", 0.50
    compare.LONG, compare.SHORT, compare.MODELS = OLD + NEW, [], {LUNA: compare.MODELS[LUNA]}
    compare.run, compare.check, compare.report, compare.__doc__ = run, check, report, __doc__


if __name__ == "__main__":
    settle()
    sys.exit(compare.main(sys.argv[1:]))
