"""Does starting the recognizer again lose words? Two runs of hour.py on the same sound, the second with --renew.
  usage: renew_words.py PLAIN/words.jsonl RENEWED/words.jsonl      prints counts only
Compared window by window by time, never as one long text: the sound repeats, and a whole-text comparison jumps between repeats."""
import difflib, json, random, re, sys


def load(f):
    words, late, renewed = {0: [], 1: []}, [], []
    for e in map(json.loads, open(f)):
        if e["ev"] == "renewed":
            renewed.append((e["s"], e["at"]))
        if e["ev"] == "res" and e["final"]:
            late.append(e["t"] - e["b"])
            words[e["s"]] += [((a + b) / 2, w) for text, a, b, _ in e["runs"] for w in re.findall(r"\w+", text.lower())]
    return {s: sorted(w) for s, w in words.items()}, sorted(late), renewed


def alone(x, y, t, half):
    """Words of x in the window with no partner in y, whose window is 3 s wider on each side; and how many x has."""
    a, b = ([w for at, w in side if abs(at - t) <= h] for side, h in ((x, half), (y, half + 3)))
    return len(a) - sum(m.size for m in difflib.SequenceMatcher(None, a, b, autojunk=False).get_matching_blocks()), len(a)


(plain, late, _), (new, late2, renewed) = map(load, sys.argv[1:3])
for name, l in (("plain", late), ("renewed", late2)):
    print(f"{name}: final text after its sound, middle {l[len(l) // 2]:.2f} s, most {l[-1]:.2f} s")
random.seed(1)
for s in (0, 1):
    at = [t for q, t in renewed if q == s]
    other = [t for t in (random.uniform(30, 10770) for _ in range(3000)) if all(abs(t - u) > 40 for u in at)]
    for where, times in (("at the restarts", at), ("elsewhere", other)):
        lost, new_ = ([alone(x, y, t, 15) for t in times] for x, y in ((plain[s], new[s]), (new[s], plain[s])))
        share = lambda c: 100 * sum(n for n, _ in c) / max(1, sum(of for _, of in c))
        print(f"side {s}, {where}: {share(lost):.1f}% of the words not in the renewed run, {share(new_):.1f}% only there")
